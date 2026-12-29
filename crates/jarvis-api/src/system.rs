//! Watching and controlling this computer. `jarvis_agent::Tools` has the rules.

use axum::{
    Json,
    extract::{Extension, Path, State, rejection::PathRejection},
};
use jarvis_agent::{Access, Caller, Origin, RunView, Section};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    app::AppState,
    auth::DeviceId,
    chat::{Payload, rejected},
    conversations::Id,
    error::ApiError,
};

const MAX_HISTORY: u32 = 100;

#[derive(Serialize)]
pub struct RunList {
    access: Access,
    /// Newest first.
    runs: Vec<RunView>,
}

#[derive(Deserialize)]
pub struct Decision {
    approve: bool,
}

pub async fn inspect(
    State(state): State<AppState>,
    section: Result<Path<Section>, PathRejection>,
) -> Result<Json<Value>, ApiError> {
    let Path(section) = section.map_err(|_| ApiError::invalid("There is no such section"))?;
    Ok(Json(state.tools.inspect(section).await?))
}

pub async fn runs(State(state): State<AppState>) -> Result<Json<RunList>, ApiError> {
    let runs = state.store.tool_runs(MAX_HISTORY).await?;
    Ok(Json(RunList {
        access: state.tools.access(),
        runs: runs.into_iter().map(|run| state.tools.view(run)).collect(),
    }))
}

/// Runs a tool for the user. The answer is a run that is over, or one that is
/// `pending` and has to be decided.
pub async fn run(
    State(state): State<AppState>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Path(name): Path<String>,
    payload: Payload<Value>,
) -> Result<Json<RunView>, ApiError> {
    let Json(arguments) = payload.map_err(rejected)?;
    let caller = Caller {
        origin: Origin::User,
        device: Some(device),
        message: None,
    };
    let requested = state.tools.request(&name, &arguments, caller).await?;
    Ok(Json(requested.view))
}

pub async fn decide(
    State(state): State<AppState>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Id(id): Id,
    payload: Payload<Decision>,
) -> Result<Json<RunView>, ApiError> {
    let Json(decision) = payload.map_err(rejected)?;
    let decided = state.tools.decide(id, decision.approve, Some(device));
    Ok(Json(decided.await?))
}
