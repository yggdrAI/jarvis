//! Durable storage for JARVIS, in SQLite.

mod devices;
mod model;
mod store;
#[cfg(test)]
mod tests;
mod tool_runs;

pub use devices::{DEVICE_IDLE_LIFETIME, DEVICE_LIFETIME, Device, PAIRING_CODE_LIFETIME};
pub use model::{
    Conversation, ConversationWithMessages, Message, MessageRole, MessageStatus, Reply,
};
pub use store::{Store, StoreError, now_ms};
pub use tool_runs::{ToolOrigin, ToolRisk, ToolRun, ToolStatus};
