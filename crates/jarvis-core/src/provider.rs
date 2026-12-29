use std::fmt;

use futures_util::{future::BoxFuture, stream::BoxStream};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    /// The result of a tool. Clients cannot claim one.
    #[serde(skip_deserializing)]
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
    /// What the assistant asked for in this message.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    /// The tool that a `Tool` message is the result of.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

/// Something a model can ask for. `parameters` is a JSON schema.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// A request by the model. Nothing about it can be trusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    #[serde(default)]
    pub arguments: Value,
}

impl ChatMessage {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            tool_calls: Vec::new(),
            tool_name: None,
        }
    }

    pub fn tool_result(tool: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            tool_name: Some(tool.into()),
            ..Self::new(Role::Tool, content)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FinishReason {
    /// The model finished its reply.
    Stop,
    /// The reply was cut off by the token limit.
    Length,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct GenerationStats {
    pub output_tokens: u64,
    pub tokens_per_second: f64,
}

/// One step of a streamed reply. A successful stream ends with `Done`.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    /// Reasoning emitted before the answer. Not part of the answer itself.
    Thinking(String),
    Content(String),
    /// The model wants a tool to run. It continues in a new chat that has the
    /// result.
    ToolCall(ToolCall),
    Done {
        reason: FinishReason,
        stats: GenerationStats,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelStatus {
    /// The model is installed and can be used.
    pub available: bool,
    /// The model is in memory now, so the next reply starts quickly.
    pub loaded: bool,
    /// Share of the loaded model held in GPU memory, 0 to 100.
    pub gpu_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// The provider could not be reached.
    Unreachable(String),
    /// The configured model is not installed.
    ModelNotFound(String),
    /// The provider answered with an error, or something unintelligible.
    Failed(String),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(detail) => write!(f, "model provider unreachable: {detail}"),
            Self::ModelNotFound(model) => write!(f, "model not installed: {model}"),
            Self::Failed(detail) => write!(f, "model provider failed: {detail}"),
        }
    }
}

impl std::error::Error for ProviderError {}

pub type ChatStream = BoxStream<'static, Result<ChatEvent, ProviderError>>;

/// A source of chat completions. Dropping the returned stream must cancel the
/// generation behind it.
pub trait ModelProvider: Send + Sync {
    fn name(&self) -> &str;
    fn model(&self) -> &str;
    /// True when prompts never leave this machine.
    fn is_local(&self) -> bool;
    fn status(&self) -> BoxFuture<'_, Result<ModelStatus, ProviderError>>;
    /// A model that cannot use tools answers without them.
    fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<ToolSpec>,
    ) -> BoxFuture<'_, Result<ChatStream, ProviderError>>;
}
