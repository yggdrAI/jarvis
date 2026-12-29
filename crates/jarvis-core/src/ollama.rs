use std::{collections::VecDeque, time::Duration};

use futures_util::{
    StreamExt,
    future::BoxFuture,
    stream::{self, BoxStream},
};
use reqwest::{Client, StatusCode, Url};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    ChatEvent, ChatMessage, ChatStream, FinishReason, GenerationStats, ModelProvider, ModelStatus,
    ProviderError, Role, ToolCall, ToolSpec,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const STATUS_TIMEOUT: Duration = Duration::from_secs(3);
/// Longest silence tolerated mid-reply. Has to cover loading a cold model.
const READ_TIMEOUT: Duration = Duration::from_secs(180);
/// Ollama defaults to 4096, which reasoning alone can fill. 8192 still fits
/// Qwen3 4B in 8 GB of VRAM.
const CONTEXT_TOKENS: u32 = 8192;
/// A stream line is normally under 1 KB; this only guards against a runaway.
const MAX_LINE_BYTES: usize = 1024 * 1024;

pub struct OllamaProvider {
    client: Client,
    base_url: String,
    model: String,
    local: bool,
}

impl OllamaProvider {
    pub fn new(base_url: &str, model: impl Into<String>) -> Result<Self, ProviderError> {
        let url = Url::parse(base_url)
            .map_err(|e| ProviderError::Failed(format!("invalid Ollama URL {base_url:?}: {e}")))?;
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .map_err(|e| ProviderError::Failed(e.to_string()))?;
        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            model: model.into(),
            local,
        })
    }

    async fn models(&self, path: &str) -> Result<Vec<ModelEntry>, ProviderError> {
        let response = self
            .client
            .get(format!("{}{path}", self.base_url))
            .timeout(STATUS_TIMEOUT)
            .send()
            .await
            .map_err(transport_error)?
            .error_for_status()
            .map_err(|e| ProviderError::Failed(e.to_string()))?;
        let list: ModelList = response
            .json()
            .await
            .map_err(|e| ProviderError::Failed(e.to_string()))?;
        Ok(list.models)
    }

    async fn fetch_status(&self) -> Result<ModelStatus, ProviderError> {
        let (installed, running) =
            futures_util::try_join!(self.models("/api/tags"), self.models("/api/ps"))?;
        let loaded = running.iter().find(|m| self.is_model(&m.name));
        Ok(ModelStatus {
            available: installed.iter().any(|m| self.is_model(&m.name)),
            loaded: loaded.is_some(),
            gpu_percent: loaded
                .filter(|m| m.size > 0)
                .map(|m| (m.size_vram.min(m.size) * 100 / m.size) as u8),
        })
    }

    /// Ollama reports untagged models as `name:latest`.
    fn is_model(&self, name: &str) -> bool {
        name == self.model || name.strip_suffix(":latest") == Some(self.model.as_str())
    }

    async fn start_chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<ToolSpec>,
    ) -> Result<ChatStream, ProviderError> {
        let messages: Vec<Value> = messages.iter().map(wire_message).collect();
        match self.request_chat(&messages, &tools).await {
            Err(ProviderError::Failed(detail))
                if !tools.is_empty() && detail.contains("does not support tools") =>
            {
                self.request_chat(&messages, &[]).await
            }
            result => result,
        }
    }

    async fn request_chat(
        &self,
        messages: &[Value],
        tools: &[ToolSpec],
    ) -> Result<ChatStream, ProviderError> {
        let mut request = json!({
            "model": self.model,
            "messages": messages,
            "stream": true,
            "options": { "num_ctx": CONTEXT_TOKENS, "num_predict": CONTEXT_TOKENS },
        });
        if !tools.is_empty() {
            request["tools"] = tools
                .iter()
                .map(|tool| json!({"type": "function", "function": tool}))
                .collect();
        }
        let response = self
            .client
            .post(format!("{}/api/chat", self.base_url))
            .json(&request)
            .send()
            .await
            .map_err(transport_error)?;

        match response.status() {
            status if status.is_success() => {}
            StatusCode::NOT_FOUND => return Err(ProviderError::ModelNotFound(self.model.clone())),
            status => {
                let detail = response
                    .json::<ErrorBody>()
                    .await
                    .map_or_else(|_| status.to_string(), |body| body.error);
                return Err(ProviderError::Failed(detail));
            }
        }

        let body = response
            .bytes_stream()
            .map(|chunk| chunk.map(|b| b.to_vec()).map_err(transport_error))
            .boxed();
        Ok(decode(body))
    }
}

impl ModelProvider for OllamaProvider {
    fn name(&self) -> &str {
        "ollama"
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn is_local(&self) -> bool {
        self.local
    }

    fn status(&self) -> BoxFuture<'_, Result<ModelStatus, ProviderError>> {
        Box::pin(self.fetch_status())
    }

    fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<ToolSpec>,
    ) -> BoxFuture<'_, Result<ChatStream, ProviderError>> {
        Box::pin(self.start_chat(messages, tools))
    }
}

fn wire_message(message: &ChatMessage) -> Value {
    let role = match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    };
    let mut wire = json!({"role": role, "content": message.content});
    if !message.tool_calls.is_empty() {
        wire["tool_calls"] = message
            .tool_calls
            .iter()
            .map(|call| json!({"function": call}))
            .collect();
    }
    if let Some(name) = &message.tool_name {
        wire["tool_name"] = json!(name);
    }
    wire
}

fn transport_error(error: reqwest::Error) -> ProviderError {
    if error.is_connect() || error.is_timeout() {
        ProviderError::Unreachable(error.to_string())
    } else {
        ProviderError::Failed(error.to_string())
    }
}

#[derive(Deserialize)]
struct ModelList {
    models: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    size_vram: u64,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StreamLine {
    message: StreamMessage,
    done: bool,
    done_reason: Option<String>,
    eval_count: u64,
    eval_duration: u64,
    error: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StreamMessage {
    content: String,
    thinking: Option<String>,
    tool_calls: Vec<StreamToolCall>,
}

#[derive(Deserialize)]
struct StreamToolCall {
    function: ToolCall,
}

struct Decoder {
    body: BoxStream<'static, Result<Vec<u8>, ProviderError>>,
    buffer: Vec<u8>,
    ready: VecDeque<Result<ChatEvent, ProviderError>>,
    finished: bool,
}

/// Turns Ollama's newline-delimited JSON into events. Network chunks do not
/// line up with JSON lines, or even with UTF-8 characters.
fn decode(body: BoxStream<'static, Result<Vec<u8>, ProviderError>>) -> ChatStream {
    let decoder = Decoder {
        body,
        buffer: Vec::new(),
        ready: VecDeque::new(),
        finished: false,
    };
    stream::unfold(decoder, |mut d| async move {
        loop {
            if let Some(event) = d.ready.pop_front() {
                return Some((event, d));
            }
            if d.finished {
                return None;
            }
            match d.body.next().await {
                Some(Ok(bytes)) => d.push(&bytes),
                Some(Err(error)) => d.fail(error),
                None => d.fail(ProviderError::Failed("reply ended unexpectedly".into())),
            }
        }
    })
    .boxed()
}

impl Decoder {
    fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
        while !self.finished
            && let Some(end) = self.buffer.iter().position(|b| *b == b'\n')
        {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            self.line(&line);
        }
        if self.buffer.len() > MAX_LINE_BYTES {
            self.fail(ProviderError::Failed("reply line too long".into()));
        }
    }

    fn line(&mut self, line: &[u8]) {
        if line.trim_ascii().is_empty() {
            return;
        }
        let line: StreamLine = match serde_json::from_slice(line) {
            Ok(line) => line,
            Err(e) => return self.fail(ProviderError::Failed(format!("invalid reply: {e}"))),
        };
        if let Some(error) = line.error {
            return self.fail(ProviderError::Failed(error));
        }
        if let Some(thinking) = line.message.thinking.filter(|t| !t.is_empty()) {
            self.ready.push_back(Ok(ChatEvent::Thinking(thinking)));
        }
        if !line.message.content.is_empty() {
            self.ready
                .push_back(Ok(ChatEvent::Content(line.message.content)));
        }
        for call in line.message.tool_calls {
            self.ready.push_back(Ok(ChatEvent::ToolCall(call.function)));
        }
        if line.done {
            let seconds = line.eval_duration as f64 / 1e9;
            self.ready.push_back(Ok(ChatEvent::Done {
                reason: match line.done_reason.as_deref() {
                    Some("length") => FinishReason::Length,
                    _ => FinishReason::Stop,
                },
                stats: GenerationStats {
                    output_tokens: line.eval_count,
                    tokens_per_second: if seconds > 0.0 {
                        line.eval_count as f64 / seconds
                    } else {
                        0.0
                    },
                },
            }));
            self.finished = true;
        }
    }

    fn fail(&mut self, error: ProviderError) {
        self.ready.push_back(Err(error));
        self.finished = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http, routing::get, routing::post};

    async fn run(chunks: Vec<&[u8]>) -> Vec<Result<ChatEvent, ProviderError>> {
        let chunks: Vec<_> = chunks.into_iter().map(|c| Ok(c.to_vec())).collect();
        decode(stream::iter(chunks).boxed()).collect().await
    }

    /// Serves canned responses on a free port and returns its base URL.
    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("http://{address}")
    }

    #[tokio::test]
    async fn decodes_thinking_content_and_stats() {
        let events = run(vec![
            b"{\"message\":{\"content\":\"\",\"thinking\":\"hm\"},\"done\":false}\n{\"message\":{\"content\":\"Hi\"},\"done\":false}\n",
            b"{\"message\":{\"content\":\"\"},\"done\":true,\"done_reason\":\"length\",\"eval_count\":50,\"eval_duration\":500000000}\n",
        ])
        .await;
        assert_eq!(
            events,
            vec![
                Ok(ChatEvent::Thinking("hm".into())),
                Ok(ChatEvent::Content("Hi".into())),
                Ok(ChatEvent::Done {
                    reason: FinishReason::Length,
                    stats: GenerationStats {
                        output_tokens: 50,
                        tokens_per_second: 100.0
                    },
                }),
            ]
        );
    }

    #[tokio::test]
    async fn decodes_tool_calls() {
        let events = run(vec![
            b"{\"message\":{\"content\":\"\",\"tool_calls\":[{\"id\":\"x\",\"function\":{\"index\":0,\"name\":\"f\",\"arguments\":{\"a\":1}}},{\"function\":{\"name\":\"g\"}}]},\"done\":true}\n",
        ])
        .await;
        let call = |name: &str, arguments| {
            Ok(ChatEvent::ToolCall(ToolCall {
                name: name.into(),
                arguments,
            }))
        };
        assert_eq!(
            events[..2],
            [call("f", json!({"a": 1})), call("g", Value::Null)]
        );
        assert_eq!(events.len(), 3);
    }

    #[tokio::test]
    async fn sends_tools_only_to_models_that_can_use_them() {
        let base = serve(Router::new().route(
            "/api/chat",
            post(|Json(request): Json<Value>| async move {
                if request["tools"][0]["function"]["name"] == "f" {
                    let error = json!({"error": "m does not support tools"});
                    return (http::StatusCode::BAD_REQUEST, error.to_string());
                }
                let content = request["messages"].to_string();
                let line = json!({"message": {"content": content}, "done": true});
                (http::StatusCode::OK, format!("{line}\n"))
            }),
        ))
        .await;
        let mut asked = ChatMessage::new(Role::Assistant, "");
        asked.tool_calls.push(ToolCall {
            name: "f".into(),
            arguments: json!({}),
        });
        let tool = ToolSpec {
            name: "f".into(),
            description: String::new(),
            parameters: json!({}),
        };
        let provider = OllamaProvider::new(&base, "m").unwrap();
        let messages = vec![asked, ChatMessage::tool_result("f", "42")];
        let events: Vec<_> = provider
            .chat(messages, vec![tool])
            .await
            .unwrap()
            .collect()
            .await;
        let Ok(ChatEvent::Content(sent)) = &events[0] else {
            panic!("{events:?}")
        };
        assert_eq!(
            serde_json::from_str::<Value>(sent).unwrap(),
            json!([
                {"role": "assistant", "content": "",
                 "tool_calls": [{"function": {"name": "f", "arguments": {}}}]},
                {"role": "tool", "content": "42", "tool_name": "f"},
            ])
        );
    }

    #[tokio::test]
    async fn survives_chunks_split_inside_a_character() {
        let line = "{\"message\":{\"content\":\"é🙂\"},\"done\":true}\n".as_bytes();
        for split in 1..line.len() {
            let events = run(vec![&line[..split], &line[split..]]).await;
            assert_eq!(events[0], Ok(ChatEvent::Content("é🙂".into())));
            assert_eq!(events.len(), 2);
        }
    }

    #[tokio::test]
    async fn reports_errors_and_truncation() {
        let events = run(vec![b"{\"error\":\"out of memory\"}\n"]).await;
        assert_eq!(
            events,
            vec![Err(ProviderError::Failed("out of memory".into()))]
        );

        let events = run(vec![b"{\"message\":{\"content\":\"Hi\"},\"done\":false}\n"]).await;
        assert_eq!(events.len(), 2);
        assert!(
            events[1].is_err(),
            "a cut-off stream must not look complete"
        );
    }

    #[tokio::test]
    async fn reads_model_status() {
        let base = serve(
            Router::new()
                .route(
                    "/api/tags",
                    get(|| async { Json(json!({"models": [{"name": "m:latest"}]})) }),
                )
                .route(
                    "/api/ps",
                    get(|| async {
                        Json(json!({"models": [{"name": "m:latest", "size": 200, "size_vram": 150}]}))
                    }),
                ),
        )
        .await;
        let status = OllamaProvider::new(&base, "m").unwrap().status().await;
        assert_eq!(
            status,
            Ok(ModelStatus {
                available: true,
                loaded: true,
                gpu_percent: Some(75)
            })
        );
        let other = OllamaProvider::new(&base, "other").unwrap();
        assert!(!other.status().await.unwrap().available);
    }

    #[tokio::test]
    async fn distinguishes_missing_model_from_unreachable() {
        let base = serve(Router::new().route(
            "/api/chat",
            post(|| async { (http::StatusCode::NOT_FOUND, Json(json!({"error": "x"}))) }),
        ))
        .await;
        let missing = OllamaProvider::new(&base, "m")
            .unwrap()
            .chat(vec![], vec![])
            .await;
        assert_eq!(
            missing.err(),
            Some(ProviderError::ModelNotFound("m".into()))
        );

        // Bind then drop, so the port is known to be closed.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let down = OllamaProvider::new(&closed, "m").unwrap().status().await;
        assert!(matches!(down, Err(ProviderError::Unreachable(_))));
    }

    #[test]
    fn knows_when_it_is_local() {
        let local = |url| OllamaProvider::new(url, "m").unwrap().is_local();
        assert!(local("http://127.0.0.1:11434"));
        assert!(!local("http://127.0.0.1.example.com"));
        assert!(OllamaProvider::new("nope", "m").is_err());
    }
}
