use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct Conversation {
    #[sqlx(try_from = "String")]
    pub id: Uuid,
    pub title: String,
    pub created_at: i64,
    /// When the last message was sent. Renaming does not count.
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationWithMessages {
    #[serde(flatten)]
    pub conversation: Conversation,
    /// Oldest first.
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum MessageStatus {
    /// Still being generated.
    #[default]
    Streaming,
    Done,
    /// Ended early, on request or because the client went away.
    Stopped,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromRow)]
pub struct Message {
    #[sqlx(try_from = "String")]
    pub id: Uuid,
    pub role: MessageRole,
    pub created_at: i64,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub body: Reply,
}

/// The parts of a message that change while it is generated. A user message has
/// only content, and is `Done` from the start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, FromRow)]
pub struct Reply {
    pub content: String,
    pub thinking: Option<String>,
    pub thinking_ms: Option<i64>,
    pub status: MessageStatus,
    /// Why generation failed, in words for the user.
    pub error: Option<String>,
    /// The reply hit the length limit.
    #[serde(default)]
    pub cut_off: bool,
    pub output_tokens: Option<i64>,
    pub tokens_per_second: Option<f64>,
}
