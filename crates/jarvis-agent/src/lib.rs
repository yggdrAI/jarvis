//! What JARVIS can do on this computer, and the rules for doing it.
//!
//! `Platform` is what an operating system adapter provides. `Tools` is the only
//! way to change anything through it: it validates, asks for approval, applies
//! limits and keeps the audit log.

mod call;
mod error;
mod files;
#[cfg(target_os = "linux")]
mod linux;
mod platform;
#[cfg(test)]
mod tests;
mod tools;

pub use call::{Action, AudioTarget, Call, FileAction, Origin, Query, ServiceAction};
pub use error::Error;
pub use files::Files;
pub use platform::*;
pub use tools::{Access, Caller, Requested, RunView, Section, Tools, Waiter};

use std::sync::Arc;

/// The adapter for the system JARVIS is running on.
pub fn native_platform() -> Arc<dyn Platform> {
    #[cfg(target_os = "linux")]
    return Arc::new(linux::Linux::default());
    #[cfg(not(target_os = "linux"))]
    return Arc::new(Unsupported);
}
