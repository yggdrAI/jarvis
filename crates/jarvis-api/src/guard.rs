use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header, uri::Authority},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{app::AppState, error::ApiError};

/// Keeps websites the user visits from driving the assistant.
///
/// Listening on loopback is not enough, because a browser will happily send
/// requests there. The `Host` check stops DNS rebinding and the `Origin` check
/// stops cross-site requests. No CORS headers are sent, so other origins
/// cannot read responses either.
pub async fn local_only(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !host_is_loopback(request.headers()) || !origin_is_allowed(request.headers(), &state.origins)
    {
        return ApiError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "This API only accepts requests from the local JARVIS app.",
        )
        .into_response();
    }
    next.run(request).await
}

fn host_is_loopback(headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .and_then(|host| host.parse::<Authority>().ok())
        .is_some_and(|host| matches!(host.host(), "localhost" | "127.0.0.1" | "[::1]"))
}

/// Non-browser clients such as curl send no `Origin`, and are allowed.
fn origin_is_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    headers.get(header::ORIGIN).is_none_or(|origin| {
        origin
            .to_str()
            .is_ok_and(|origin| allowed.iter().any(|a| a == origin))
    })
}
