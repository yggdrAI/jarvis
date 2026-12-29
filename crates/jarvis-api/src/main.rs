mod app;
mod auth;
mod chat;
mod cli;
mod config;
mod conversations;
mod error;
mod guard;
mod replies;
mod system;
#[cfg(test)]
mod tests;

use std::{
    env, error::Error, fs::DirBuilder, net::Ipv4Addr, path::Path, process::ExitCode, sync::Arc,
};

use jarvis_agent::{Tools, native_platform};
use jarvis_core::OllamaProvider;
use jarvis_memory::{Store, now_ms};

use crate::{app::AppState, cli::Command, config::Config, replies::ActiveReplies};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("JARVIS: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let command = Command::parse(env::args().skip(1))?;
    if let Command::Help = command {
        cli::print_usage();
        return Ok(());
    }
    let config = Config::from_env()?;
    match command {
        Command::Serve | Command::Help => serve(config).await,
        Command::Pair => cli::pair(&open_store(&config).await?).await,
        Command::Devices => cli::devices(&open_store(&config).await?).await,
        Command::Revoke(id) => cli::revoke(&open_store(&config).await?, id).await,
        Command::RevokeAll => cli::revoke_all(&open_store(&config).await?).await,
    }
}

async fn serve(config: Config) -> Result<(), Box<dyn Error>> {
    // Before opening the database, so a second copy stops here.
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, config.port))
        .await
        .map_err(|e| format!("Cannot listen on 127.0.0.1:{}: {e}", config.port))?;
    let store = open_store(&config).await?;
    store.tidy_tool_runs(now_ms()).await?;
    let unpaired = store.devices(now_ms()).await?.is_empty();
    let provider = OllamaProvider::new(&config.ollama_url, config.model)?;
    let state = AppState {
        provider: Arc::new(provider),
        tools: Tools::new(
            native_platform(),
            config.files,
            store.clone(),
            config.access,
        ),
        store,
        replies: ActiveReplies::default(),
        origins: config.allowed_origins.into(),
    };

    println!("==================================");
    println!("       JARVIS CORE v{}", env!("CARGO_PKG_VERSION"));
    println!("==================================");
    println!("API: http://{}", listener.local_addr()?);
    println!("Data: {}", config.data_dir.display());
    println!("Status: ONLINE");
    if unpaired {
        println!(
            "No device is paired yet. In another terminal, run: cargo run -p jarvis-api -- pair"
        );
    }

    axum::serve(listener, app::router(state)).await?;
    Ok(())
}

async fn open_store(config: &Config) -> Result<Store, String> {
    create_private_dir(&config.data_dir)
        .map_err(|e| format!("Cannot create {}: {e}", config.data_dir.display()))?;
    let database = config.data_dir.join("jarvis.db");
    Store::open(&database)
        .await
        .map_err(|e| format!("Cannot open {}: {e}", database.display()))
}

/// Chats are private, so other users of this computer get no access. An
/// existing directory keeps its permissions.
fn create_private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}
