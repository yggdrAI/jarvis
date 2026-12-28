use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json,
    Router,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;

#[derive(Clone)]
struct AppState {
    client: Client,
}

#[derive(Deserialize)]
struct ChatRequest {
    message: String,
}

#[derive(Serialize)]
struct ChatResponse {
    response: String,
    model: String,
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "online",
        "name": "JARVIS",
        "version": "0.1.0"
    }))
}

async fn chat(
    State(state): State<AppState>,
    Json(payload): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, (StatusCode, String)> {
    if payload.message.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Message cannot be empty".into(),
        ));
    }

    let ollama_request = json!({
        "model": "qwen3:4b",
        "messages": [
            {
                "role": "system",
                "content": "You are JARVIS, a helpful, intelligent and calm personal AI assistant. Be accurate, concise and honest. Never claim to have performed actions unless a tool actually confirms them."
            },
            {
                "role": "user",
                "content": payload.message
            }
        ],
        "stream": false
    });

    let response = state.client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&ollama_request)
        .send()
        .await
        .map_err(|e| (
            StatusCode::BAD_GATEWAY,
            format!("Ollama connection failed: {}", e),
        ))?;

    if !response.status().is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            "Ollama returned an error".into(),
        ));
    }

    let result: Value = response.json()
        .await
        .map_err(|e| (
            StatusCode::BAD_GATEWAY,
            format!("Invalid Ollama response: {}", e),
        ))?;

    let answer = result["message"]["content"]
        .as_str()
        .unwrap_or("No response received")
        .to_string();

    Ok(Json(ChatResponse {
        response: answer,
        model: "qwen3:4b".into(),
    }))
}

#[tokio::main]
async fn main() {
    let state = AppState {
        client: Client::new(),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/chat", post(chat))
        .with_state(state);

    let address = SocketAddr::from(([127, 0, 0, 1], 3000));

    println!("==================================");
    println!("       JARVIS CORE v0.1.0");
    println!("==================================");
    println!("API: http://127.0.0.1:3000");
    println!("Status: ONLINE");

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("Failed to bind server");

    axum::serve(listener, app)
        .await
        .expect("Server failed");
}
