//! Generates replies and stores them as they are generated.

use std::{
    collections::HashSet,
    convert::Infallible,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Bytes,
    extract::{Extension, State},
    http::StatusCode,
    response::Response,
};
use futures_util::{StreamExt, stream};
use jarvis_agent::{Caller, Origin, RunView};
use jarvis_core::{
    ChatEvent, ChatMessage, FinishReason, GenerationStats, ProviderError, Role, ToolCall,
};
use jarvis_memory::{MessageRole, MessageStatus, Reply};
use serde::Deserialize;
use serde_json::json;
use tokio::{sync::mpsc, time};
use uuid::Uuid;

use crate::{
    app::AppState,
    auth::DeviceId,
    chat::{Payload, StreamLine, check_content, ndjson, rejected, with_system_prompt},
    conversations::Id,
    error::{ApiError, ErrorInfo},
};

const MAX_HISTORY_MESSAGES: u32 = 100;
/// Far beyond the model's context window.
const MAX_HISTORY_CHARS: usize = 100_000;
/// How much of a reply a crash can lose.
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(1);
/// A reply that was just stopped needs a moment to be stored.
const BUSY_WAIT: Duration = Duration::from_secs(2);
/// How often a model can look at results and ask for more, in one reply.
const MAX_TOOL_ROUNDS: usize = 6;
const MAX_TOOL_CALLS: usize = 12;
/// About 1500 tokens, of the 8192 there are.
const MAX_RESULT_CHARS: usize = 5000;

#[derive(Deserialize)]
pub struct SendRequest {
    /// Chosen by the client. Sending the latest message again replaces its
    /// reply, so retries never duplicate anything.
    #[serde(default = "Uuid::new_v4")]
    id: Uuid,
    #[serde(default = "Uuid::new_v4")]
    reply_id: Uuid,
    content: String,
}

/// Conversations with a reply in progress.
#[derive(Clone, Default)]
pub struct ActiveReplies(Arc<Mutex<HashSet<Uuid>>>);

/// Holds a conversation's place in `ActiveReplies` until dropped.
struct ActiveReply {
    replies: ActiveReplies,
    conversation_id: Uuid,
}

impl ActiveReplies {
    fn lock(&self) -> MutexGuard<'_, HashSet<Uuid>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_active(&self, conversation_id: Uuid) -> bool {
        self.lock().contains(&conversation_id)
    }

    /// Waits briefly for a reply that is finishing. None if it is not.
    async fn begin(&self, conversation_id: Uuid) -> Option<ActiveReply> {
        let deadline = Instant::now() + BUSY_WAIT;
        while !self.lock().insert(conversation_id) {
            if Instant::now() >= deadline {
                return None;
            }
            time::sleep(Duration::from_millis(20)).await;
        }
        Some(ActiveReply {
            replies: self.clone(),
            conversation_id,
        })
    }
}

impl Drop for ActiveReply {
    fn drop(&mut self) {
        self.replies.lock().remove(&self.conversation_id);
    }
}

/// Stores a user message, then streams the reply to it as newline-delimited
/// JSON. A successful response means the message is stored. A `done` line means
/// the reply is too. If the client disconnects, generation stops and what was
/// generated is kept.
pub async fn send(
    State(state): State<AppState>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Id(conversation_id): Id,
    payload: Payload<SendRequest>,
) -> Result<Response, ApiError> {
    let Json(request) = payload.map_err(rejected)?;
    check_content(&request.content)?;

    let active = state.replies.begin(conversation_id).await.ok_or_else(|| {
        ApiError::new(
            StatusCode::CONFLICT,
            "busy",
            "JARVIS is already replying in this chat.",
        )
    })?;
    let history = state
        .store
        .begin_reply(
            conversation_id,
            request.id,
            &request.content,
            request.reply_id,
            MAX_HISTORY_MESSAGES,
        )
        .await?;

    let (lines, receiver) = mpsc::channel(64);
    // Its own task, so that it outlives the connection and can store the reply.
    tokio::spawn(generate(
        state,
        active,
        device,
        request.reply_id,
        recent(history),
        lines,
    ));
    Ok(ndjson(stream::unfold(receiver, |mut receiver| async {
        let line = receiver.recv().await?;
        Some((Ok::<_, Infallible>(line), receiver))
    })))
}

/// The newest messages that fit, without replies that failed before starting.
fn recent(history: Vec<(MessageRole, String)>) -> Vec<ChatMessage> {
    let mut chars = 0;
    let mut messages: Vec<ChatMessage> = history
        .into_iter()
        .rev()
        .filter(|(_, content)| !content.trim().is_empty())
        .enumerate()
        .take_while(|(index, (_, content))| {
            chars += content.chars().count();
            *index == 0 || chars <= MAX_HISTORY_CHARS
        })
        .map(|(_, (role, content))| {
            let role = match role {
                MessageRole::User => Role::User,
                MessageRole::Assistant => Role::Assistant,
            };
            ChatMessage::new(role, content)
        })
        .collect();
    messages.reverse();
    messages
}

async fn generate(
    state: AppState,
    active: ActiveReply,
    device: Uuid,
    reply_id: Uuid,
    messages: Vec<ChatMessage>,
    lines: mpsc::Sender<Bytes>,
) {
    let mut reply = Reply::default();
    let last_line = tokio::select! {
        biased;
        line = run(&state, device, reply_id, messages, &mut reply, &lines) => line,
        () = lines.closed() => None,
    };
    if last_line.is_none() {
        reply.status = MessageStatus::Stopped;
    }

    let last_line = match state.store.save_reply(reply_id, &reply).await {
        Ok(_) => last_line,
        Err(error) => Some(StreamLine::Error(ErrorInfo::logged(error))),
    };
    // Released before the client hears the reply is over and sends the next.
    drop(active);
    if let Some(line) = last_line {
        let _ = lines.send(line.to_bytes()).await;
    }
}

/// Fills in the reply, passing it on as it grows, and runs the tools that the
/// model asks for on the way. Returns the line that ends the stream, or None if
/// the conversation was deleted.
async fn run(
    state: &AppState,
    device: Uuid,
    reply_id: Uuid,
    messages: Vec<ChatMessage>,
    reply: &mut Reply,
    lines: &mpsc::Sender<Bytes>,
) -> Option<StreamLine> {
    let started = Instant::now();
    // Results describe this computer, so they only go to a model that runs here.
    let mut tools = match state.provider.is_local() {
        true => state.tools.specs(),
        false => Vec::new(),
    };
    let mut messages = with_system_prompt(messages, !tools.is_empty());
    let mut calls_left = MAX_TOOL_CALLS;
    let mut tokens = 0;
    let mut seconds = 0.0;
    let mut saved_at = Instant::now();

    for round in 0.. {
        if round == MAX_TOOL_ROUNDS || calls_left == 0 {
            // It has to answer with what it has.
            tools.clear();
        }
        let mut events = match state.provider.chat(messages.clone(), tools.clone()).await {
            Ok(events) => events,
            Err(error) => return Some(fail(reply, error)),
        };
        let mut calls: Vec<ToolCall> = Vec::new();
        let content_before = reply.content.len();
        let thinking_before = reply.thinking.as_ref().map_or(0, String::len);
        let reason = loop {
            let line = match events.next().await {
                Some(Ok(ChatEvent::Thinking(text))) => {
                    let thinking = reply.thinking.get_or_insert_default();
                    let text = spaced(thinking, thinking_before, text);
                    thinking.push_str(&text);
                    StreamLine::Thinking { text }
                }
                Some(Ok(ChatEvent::Content(text))) => {
                    reply
                        .thinking_ms
                        .get_or_insert_with(|| started.elapsed().as_millis() as i64);
                    let text = spaced(&reply.content, content_before, text);
                    reply.content.push_str(&text);
                    StreamLine::Content { text }
                }
                Some(Ok(ChatEvent::ToolCall(call))) => {
                    calls.push(call);
                    continue;
                }
                Some(Ok(ChatEvent::Done { reason, stats })) => {
                    tokens += stats.output_tokens;
                    if stats.tokens_per_second > 0.0 {
                        seconds += stats.output_tokens as f64 / stats.tokens_per_second;
                    }
                    break reason;
                }
                Some(Err(error)) => return Some(fail(reply, error)),
                None => {
                    let error = ProviderError::Failed("reply ended without finishing".into());
                    return Some(fail(reply, error));
                }
            };
            // If this fails the client is gone, which the caller notices.
            let _ = lines.send(line.to_bytes()).await;

            if saved_at.elapsed() >= CHECKPOINT_INTERVAL {
                match state.store.save_reply(reply_id, reply).await {
                    Ok(true) => {}
                    Ok(false) => return None,
                    // The final save reports it if the problem persists.
                    Err(error) => eprintln!("[jarvis-api] could not save progress: {error}"),
                }
                saved_at = Instant::now();
            }
        };

        if calls.is_empty() || tools.is_empty() {
            let stats = GenerationStats {
                output_tokens: tokens,
                tokens_per_second: if seconds > 0.0 {
                    tokens as f64 / seconds
                } else {
                    0.0
                },
            };
            reply.status = MessageStatus::Done;
            reply.cut_off = reason == FinishReason::Length;
            reply.output_tokens = Some(stats.output_tokens as i64);
            reply.tokens_per_second = Some(stats.tokens_per_second);
            return Some(StreamLine::Done { reason, stats });
        }

        calls.truncate(calls_left);
        calls_left -= calls.len();
        let mut asked = ChatMessage::new(Role::Assistant, &reply.content[content_before..]);
        asked.tool_calls = calls.clone();
        messages.push(asked);
        for call in calls {
            let result = use_tool(state, device, reply_id, &call, lines).await;
            messages.push(ChatMessage::tool_result(call.name, result));
        }
    }
    unreachable!("the last round has no tools")
}

/// Runs a tool, waiting for approval if it needs it, and returns what the model
/// gets to know. The client follows along.
async fn use_tool(
    state: &AppState,
    device: Uuid,
    reply_id: Uuid,
    call: &ToolCall,
    lines: &mpsc::Sender<Bytes>,
) -> String {
    let caller = Caller {
        origin: Origin::Model,
        device: Some(device),
        message: Some(reply_id),
    };
    let show = async |view: &RunView| {
        let run = Box::new(RunView {
            result: None,
            ..view.clone()
        });
        let _ = lines.send(StreamLine::Tool { run }.to_bytes()).await;
    };
    let requested = state.tools.request(&call.name, &call.arguments, caller);
    let mut view = match requested.await {
        Ok(requested) => {
            show(&requested.view).await;
            match requested.waiter {
                None => requested.view,
                Some(waiter) => match waiter.wait().await {
                    Some(view) => {
                        show(&view).await;
                        view
                    }
                    None => requested.view,
                },
            }
        }
        Err(error) => {
            let info = ErrorInfo::logged(error);
            return json!({"status": "failed", "error": info.message}).to_string();
        }
    };
    let result = match view.result.take() {
        Some(result) => result.to_string(),
        None => json!({"status": view.run.status, "error": view.run.error}).to_string(),
    };
    match result.char_indices().nth(MAX_RESULT_CHARS) {
        Some((end, _)) => format!("{} (cut off)", &result[..end]),
        None => result,
    }
}

/// Keeps what is written after using a tool apart from what came before.
fn spaced(before: &str, round_start: usize, text: String) -> String {
    if round_start > 0 && before.len() == round_start {
        format!("\n\n{text}")
    } else {
        text
    }
}

fn fail(reply: &mut Reply, error: ProviderError) -> StreamLine {
    let info = ErrorInfo::logged(error);
    reply.status = MessageStatus::Error;
    reply.error = Some(info.message.clone());
    StreamLine::Error(info)
}
