//! Domain types shared by every JARVIS service, and the model provider
//! abstraction that keeps the rest of the code independent of Ollama.

mod ollama;
mod provider;

pub use ollama::OllamaProvider;
pub use provider::{
    ChatEvent, ChatMessage, ChatStream, FinishReason, GenerationStats, ModelProvider, ModelStatus,
    ProviderError, Role, ToolCall, ToolSpec,
};
