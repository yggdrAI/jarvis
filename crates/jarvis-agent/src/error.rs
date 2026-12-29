use std::fmt;

/// Every message is safe to show, except the detail of `Failed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The request makes no sense as it is.
    Invalid(String),
    NotFound(String),
    /// This computer lacks the service or hardware, or it is not running.
    Unavailable(String),
    /// Understood, but not allowed.
    Blocked(String),
    TimedOut,
    /// For the log only.
    Failed(String),
}

impl Error {
    /// What to tell the user or the model.
    pub fn message(&self) -> String {
        match self {
            Self::Invalid(text)
            | Self::NotFound(text)
            | Self::Unavailable(text)
            | Self::Blocked(text) => text.clone(),
            Self::TimedOut => "It took too long. It may still have taken effect.".into(),
            Self::Failed(_) => "It failed. See the API log for details.".into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(detail) => f.write_str(detail),
            other => f.write_str(&other.message()),
        }
    }
}

impl std::error::Error for Error {}
