//! Pairing, and checking that requests come from a paired device.
//! `docs/SECURITY.md` explains the design.

use std::time::Duration;

use axum::{
    Json,
    body::Body,
    extract::{Extension, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use jarvis_memory::{DEVICE_LIFETIME, Store, now_ms};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::time;
use uuid::Uuid;

use crate::{
    app::AppState,
    chat::{NDJSON, Payload, rejected},
    error::ApiError,
};

const COOKIE: &str = "jarvis_session";
const TOKEN_BYTES: usize = 32;
const CODE_CHARS: usize = 8;
/// Crockford's base 32, which leaves out letters that look like digits.
const CODE_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const MAX_NAME_CHARS: usize = 60;
/// How soon a stream that is already running ends after access is revoked.
const RECHECK_INTERVAL: Duration = Duration::from_secs(1);

/// The device that sent a request, set by `require_device`.
#[derive(Clone, Copy)]
pub struct DeviceId(pub Uuid);

#[derive(Deserialize)]
pub struct PairRequest {
    code: String,
    /// What to call this device in the list of paired ones.
    name: String,
    delivery: Delivery,
}

/// How the client receives its token.
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Delivery {
    /// In a cookie that scripts cannot read. For browsers.
    Cookie,
    /// In the response, to be kept in the system's credential store and sent as
    /// a bearer token. For native clients.
    Token,
}

#[derive(Serialize)]
struct PairResponse {
    device_id: Uuid,
    expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

/// Creates a pairing code, replacing any earlier one.
pub async fn new_pairing_code(store: &Store) -> Result<String, Box<dyn std::error::Error>> {
    let bytes: [u8; CODE_CHARS] = random()?;
    let code: String = bytes
        .iter()
        // 256 is a multiple of 32, so every character is equally likely.
        .map(|byte| char::from(CODE_ALPHABET[usize::from(byte % 32)]))
        .collect();
    store.set_pairing_code(&hash(&code), now_ms()).await?;
    Ok(format!("{}-{}", &code[..4], &code[4..]))
}

pub async fn pair(
    State(state): State<AppState>,
    payload: Payload<PairRequest>,
) -> Result<Response, ApiError> {
    let Json(request) = payload.map_err(rejected)?;
    let name = clean_name(&request.name)?;
    let token = hex(&random::<TOKEN_BYTES>().map_err(|error| {
        eprintln!("[jarvis-api] no secure random numbers: {error}");
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "JARVIS couldn't create a secure token.",
        )
    })?);

    let device = state
        .store
        .pair(
            &hash(&normalize_code(&request.code)),
            &name,
            &hash(&token),
            now_ms(),
        )
        .await?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::FORBIDDEN,
                "invalid_code",
                "That code is wrong or no longer valid. Get a new one and try again.",
            )
        })?;

    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let token = match request.delivery {
        Delivery::Cookie => {
            headers.insert(header::SET_COOKIE, cookie(&token, DEVICE_LIFETIME / 1000));
            None
        }
        Delivery::Token => Some(token),
    };
    let body = PairResponse {
        device_id: device.id,
        expires_at: device.expires_at,
        token,
    };
    Ok((headers, Json(body)).into_response())
}

/// Revokes the device that asks.
pub async fn unpair(
    State(state): State<AppState>,
    Extension(DeviceId(id)): Extension<DeviceId>,
) -> Result<Response, ApiError> {
    state.store.revoke(id).await?;
    let clear = [(header::SET_COOKIE, cookie("", 0))];
    Ok((StatusCode::NO_CONTENT, clear).into_response())
}

/// Lets a request through only if it carries the token of a paired device.
/// Runs before the request body is read.
pub async fn require_device(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(token_hash) = token(request.headers()).map(hash) else {
        return unauthorized();
    };
    match state.store.authenticate(&token_hash, now_ms()).await {
        Ok(Some(device)) => request.extensions_mut().insert(DeviceId(device.id)),
        Ok(None) => return unauthorized(),
        Err(error) => return ApiError::from(error).into_response(),
    };

    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if response.headers().get(header::CONTENT_TYPE) == Some(&HeaderValue::from_static(NDJSON)) {
        // Ends without a `done` line, so clients see an interrupted reply.
        response = response.map(|body| {
            Body::from_stream(
                body.into_data_stream()
                    .take_until(access_lost(state.store, token_hash)),
            )
        });
    }
    response
}

/// Resolves once the token stops being valid.
async fn access_lost(store: Store, token_hash: String) {
    loop {
        time::sleep(RECHECK_INTERVAL).await;
        match store.authenticate(&token_hash, now_ms()).await {
            Ok(Some(_)) => {}
            Ok(None) => return,
            Err(error) => {
                eprintln!("[jarvis-api] ending a stream, access could not be checked: {error}");
                return;
            }
        }
    }
}

fn unauthorized() -> Response {
    let mut response = ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "This device is not paired with JARVIS, or its access has ended.",
    )
    .into_response();
    response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
}

/// An `Authorization` header is never overridden by a cookie.
fn token(headers: &HeaderMap) -> Option<&str> {
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
        return scheme.eq_ignore_ascii_case("bearer").then_some(token);
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

/// `Secure` is left out because the API is plain HTTP on this machine, where
/// some browsers would drop the cookie. It must be added if TLS ever is.
fn cookie(value: &str, max_age_seconds: i64) -> HeaderValue {
    format!("{COOKIE}={value}; Path=/api; Max-Age={max_age_seconds}; HttpOnly; SameSite=Strict")
        .try_into()
        .expect("tokens are hexadecimal")
}

fn clean_name(name: &str) -> Result<String, ApiError> {
    // Control characters could rewrite the terminal that lists devices.
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::invalid(format!(
            "A device name must have 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_owned())
}

/// Accepts a code however it was typed.
fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect()
}

fn random<const N: usize>() -> Result<[u8; N], getrandom::Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)?;
    Ok(bytes)
}

/// Tokens are 256 random bits, so a fast unsalted hash cannot be reversed. It
/// also makes the database lookup reveal nothing useful through its timing.
pub fn hash(secret: &str) -> String {
    hex(&Sha256::digest(secret))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_tokens_only_where_they_belong() {
        let headers = |pairs: &[(header::HeaderName, &'static str)]| {
            pairs
                .iter()
                .map(|(name, value)| (name.clone(), HeaderValue::from_static(value)))
                .collect::<HeaderMap>()
        };
        let cookies = headers(&[(header::COOKIE, "a=b; jarvis_session=t; c=d")]);
        assert_eq!(token(&cookies), Some("t"));
        let lookalikes = headers(&[(header::COOKIE, "xjarvis_session=t; jarvis_session2=t")]);
        assert_eq!(token(&lookalikes), None);
        let bearer = headers(&[(header::AUTHORIZATION, "bearer t")]);
        assert_eq!(token(&bearer), Some("t"));
        let both = headers(&[
            (header::AUTHORIZATION, "Basic x"),
            (header::COOKIE, "jarvis_session=t"),
        ]);
        assert_eq!(token(&both), None);
    }

    #[test]
    fn codes_can_be_typed_loosely() {
        assert_eq!(normalize_code(" abcd-oil1 "), "ABCD0111");
    }

    #[test]
    fn hashes_with_sha256() {
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
