use axum::{
    Json,
    extract::{FromRequestParts, Path, State},
    http::{StatusCode, request::Parts},
};
use jarvis_agent::RunView;
use jarvis_memory::{Conversation, ConversationWithMessages, MessageRole, MessageStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    app::AppState,
    chat::{Payload, rejected},
    error::ApiError,
};

const MAX_TITLE_CHARS: usize = 200;

/// The ID in the path.
pub struct Id(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for Id {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Path::<Uuid>::from_request_parts(parts, state)
            .await
            .map(|Path(id)| Self(id))
            .map_err(|_| ApiError::invalid("The ID is not a valid UUID"))
    }
}

#[derive(Serialize)]
pub struct ConversationList {
    conversations: Vec<Conversation>,
}

#[derive(Serialize)]
pub struct ConversationResponse {
    #[serde(flatten)]
    conversation: ConversationWithMessages,
    /// What was done for its replies, oldest first.
    tool_runs: Vec<RunView>,
}

#[derive(Deserialize)]
pub struct CreateRequest {
    /// Chosen by the client so that a repeated request creates nothing new.
    #[serde(default = "Uuid::new_v4")]
    id: Uuid,
    title: String,
}

#[derive(Deserialize)]
pub struct RenameRequest {
    title: String,
}

#[derive(Serialize)]
pub struct ImportResponse {
    /// False if the conversation was already stored.
    imported: bool,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<ConversationList>, ApiError> {
    let conversations = state.store.list().await?;
    Ok(Json(ConversationList { conversations }))
}

pub async fn create(
    State(state): State<AppState>,
    payload: Payload<CreateRequest>,
) -> Result<Json<Conversation>, ApiError> {
    let Json(request) = payload.map_err(rejected)?;
    let title = clean_title(&request.title)?;
    Ok(Json(state.store.create(request.id, &title).await?))
}

pub async fn get(
    State(state): State<AppState>,
    Id(id): Id,
) -> Result<Json<ConversationResponse>, ApiError> {
    // Checked before reading, so a reply that finishes in between is reported
    // as streaming and the client asks again.
    let active = state.replies.is_active(id);
    let mut conversation = state.store.get(id).await?;
    if !active {
        end_unfinished(&mut conversation);
    }
    let runs = state.store.tool_runs_in(id).await?;
    Ok(Json(ConversationResponse {
        conversation,
        tool_runs: runs.into_iter().map(|run| state.tools.view(run)).collect(),
    }))
}

pub async fn rename(
    State(state): State<AppState>,
    Id(id): Id,
    payload: Payload<RenameRequest>,
) -> Result<Json<Conversation>, ApiError> {
    let Json(request) = payload.map_err(rejected)?;
    let title = clean_title(&request.title)?;
    Ok(Json(state.store.rename(id, &title).await?))
}

pub async fn delete(State(state): State<AppState>, Id(id): Id) -> Result<StatusCode, ApiError> {
    state.store.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stores a whole conversation. Used to move chats out of the browser storage
/// that earlier versions kept them in.
pub async fn import(
    State(state): State<AppState>,
    payload: Payload<ConversationWithMessages>,
) -> Result<Json<ImportResponse>, ApiError> {
    let Json(mut conversation) = payload.map_err(rejected)?;
    conversation.conversation.title = clean_title(&conversation.conversation.title)?;
    end_unfinished(&mut conversation);
    let imported = state.store.import(&conversation).await?;
    Ok(Json(ImportResponse { imported }))
}

/// A reply still marked as streaming that nothing is generating was cut off,
/// for example by the API being stopped.
fn end_unfinished(conversation: &mut ConversationWithMessages) {
    for message in &mut conversation.messages {
        if message.role == MessageRole::Assistant && message.body.status == MessageStatus::Streaming
        {
            message.body.status = MessageStatus::Stopped;
        }
    }
}

fn clean_title(title: &str) -> Result<String, ApiError> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(ApiError::invalid("The title cannot be empty"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::invalid(format!(
            "A title can be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}
