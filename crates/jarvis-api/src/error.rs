use std::fmt::Display;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use jarvis_core::ProviderError;
use jarvis_memory::StoreError;
use serde::Serialize;

/// What clients see: a stable code to branch on and a sentence to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorInfo {
    pub code: &'static str,
    pub message: String,
}

impl From<ProviderError> for ErrorInfo {
    fn from(error: ProviderError) -> Self {
        match error {
            ProviderError::Unreachable(_) => Self {
                code: "provider_unreachable",
                message: "Ollama isn't responding. Check that it is running.".into(),
            },
            ProviderError::ModelNotFound(model) => Self {
                message: format!("The model {model} isn't installed. Run: ollama pull {model}"),
                code: "model_not_found",
            },
            ProviderError::Failed(_) => Self {
                code: "provider_failed",
                message: "The model stopped with an error. See the API log for details.".into(),
            },
        }
    }
}

impl From<StoreError> for ErrorInfo {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NotFound => Self {
                code: "not_found",
                message: "This chat no longer exists.".into(),
            },
            StoreError::Conflict => Self {
                code: "conflict",
                message: "This chat has changed since you opened it. Reload and try again.".into(),
            },
            StoreError::Database(_) | StoreError::Migration(_) => Self {
                code: "storage_failed",
                message: "JARVIS couldn't read or save your chats. See the API log for details."
                    .into(),
            },
        }
    }
}

impl From<jarvis_agent::Error> for ErrorInfo {
    fn from(error: jarvis_agent::Error) -> Self {
        use jarvis_agent::Error;
        Self {
            code: match error {
                Error::Invalid(_) => "invalid_request",
                Error::NotFound(_) => "not_found",
                Error::Unavailable(_) => "unavailable",
                Error::Blocked(_) => "blocked",
                Error::TimedOut => "timed_out",
                Error::Failed(_) => "system_failed",
            },
            message: error.message(),
        }
    }
}

impl ErrorInfo {
    /// Converts an error, keeping the full detail in the server log only.
    pub fn logged(error: impl Display + Into<Self>) -> Self {
        eprintln!("[jarvis-api] {error}");
        error.into()
    }
}

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub info: ErrorInfo,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            info: ErrorInfo {
                code,
                message: message.into(),
            },
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_request", message)
    }
}

impl From<ProviderError> for ApiError {
    fn from(error: ProviderError) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            info: ErrorInfo::logged(error),
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        let status = match error {
            StoreError::NotFound => StatusCode::NOT_FOUND,
            StoreError::Conflict => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self {
            status,
            info: ErrorInfo::logged(error),
        }
    }
}

impl From<jarvis_agent::Error> for ApiError {
    fn from(error: jarvis_agent::Error) -> Self {
        use jarvis_agent::Error;
        let status = match error {
            Error::Invalid(_) => StatusCode::BAD_REQUEST,
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Blocked(_) => StatusCode::FORBIDDEN,
            Error::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Error::TimedOut => StatusCode::GATEWAY_TIMEOUT,
            Error::Failed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let info = match error {
            Error::Failed(_) => ErrorInfo::logged(error),
            // Expected, and asked about every few seconds.
            _ => error.into(),
        };
        Self { status, info }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(serde_json::json!({ "error": self.info }))).into_response()
    }
}
