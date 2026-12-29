use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    middleware,
    routing::{get, post},
};
use jarvis_agent::Tools;
use jarvis_core::{ModelProvider, ModelStatus};
use jarvis_memory::Store;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    auth, chat, conversations,
    error::ErrorInfo,
    guard,
    replies::{self, ActiveReplies},
    system,
};

const MAX_BODY_BYTES: usize = 1024 * 1024;
/// Room for the most a browser keeps for one site.
const MAX_IMPORT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pub provider: Arc<dyn ModelProvider>,
    pub store: Store,
    pub replies: ActiveReplies,
    pub tools: Tools,
    pub origins: Arc<[String]>,
}

pub fn router(state: AppState) -> Router {
    // New routes belong here. Only what must work before pairing is public.
    let private = Router::new()
        .route("/api/auth/unpair", post(auth::unpair))
        .route("/api/status", get(status))
        .route("/api/chat", post(chat::chat))
        .route("/api/chat/stream", post(chat::chat_stream))
        .route(
            "/api/conversations",
            get(conversations::list).post(conversations::create),
        )
        .route(
            "/api/conversations/{id}",
            get(conversations::get)
                .patch(conversations::rename)
                .delete(conversations::delete),
        )
        .route("/api/conversations/{id}/messages", post(replies::send))
        .route(
            "/api/conversations/import",
            post(conversations::import).layer(DefaultBodyLimit::max(MAX_IMPORT_BYTES)),
        )
        .route("/api/system/{section}", get(system::inspect))
        .route("/api/tools/runs", get(system::runs))
        .route("/api/tools/runs/{id}", post(system::decide))
        .route("/api/tools/{name}", post(system::run))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_device,
        ));
    let public = Router::new()
        .route("/health", get(health))
        .route("/api/auth/pair", post(auth::pair));

    private
        .merge(public)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            guard::local_only,
        ))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "online",
        "name": "JARVIS",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

#[derive(Serialize)]
struct StatusResponse {
    provider: String,
    model: String,
    local: bool,
    /// Absent when the provider could not be asked; `error` then says why.
    model_status: Option<ModelStatus>,
    error: Option<ErrorInfo>,
}

async fn status(State(state): State<AppState>) -> Json<StatusResponse> {
    let (model_status, error) = match state.provider.status().await {
        Ok(status) => (Some(status), None),
        Err(error) => (None, Some(error.into())),
    };
    Json(StatusResponse {
        provider: state.provider.name().to_owned(),
        model: state.provider.model().to_owned(),
        local: state.provider.is_local(),
        model_status,
        error,
    })
}
