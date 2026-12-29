use std::{env, path::PathBuf};

use jarvis_agent::{Access, Files};

/// Origins of the Vite dev and preview servers.
const DEFAULT_ORIGINS: &str =
    "http://localhost:5173,http://127.0.0.1:5173,http://localhost:4173,http://127.0.0.1:4173";

pub struct Config {
    pub port: u16,
    pub ollama_url: String,
    pub model: String,
    /// Where the database lives.
    pub data_dir: PathBuf,
    /// Browser origins allowed to call the API.
    pub allowed_origins: Vec<String>,
    /// What JARVIS may do on this computer.
    pub access: Access,
    /// The folders whose files it may see and organise.
    pub files: Files,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let port = var("JARVIS_PORT", "3000");
        Ok(Self {
            port: port
                .parse()
                .map_err(|_| format!("JARVIS_PORT is not a valid port: {port:?}"))?,
            ollama_url: var("JARVIS_OLLAMA_URL", "http://127.0.0.1:11434"),
            model: var("JARVIS_MODEL", "qwen3:4b"),
            data_dir: match env::var_os("JARVIS_DATA_DIR").filter(|dir| !dir.is_empty()) {
                Some(dir) => dir.into(),
                None => dirs::data_dir()
                    .ok_or("Cannot find your data directory. Set JARVIS_DATA_DIR.")?
                    .join("jarvis"),
            },
            allowed_origins: var("JARVIS_ALLOWED_ORIGINS", DEFAULT_ORIGINS)
                .split(',')
                .map(|origin| origin.trim().to_owned())
                .filter(|origin| !origin.is_empty())
                .collect(),
            access: match var("JARVIS_TOOLS", "full").as_str() {
                "off" => Access::Off,
                "read-only" => Access::ReadOnly,
                "full" => Access::Full,
                other => {
                    return Err(format!(
                        "JARVIS_TOOLS must be off, read-only or full, not {other:?}"
                    ));
                }
            },
            files: match env::var_os("JARVIS_FILE_ROOTS").filter(|roots| !roots.is_empty()) {
                Some(roots) => Files::new(env::split_paths(&roots)),
                None => Files::user_folders(),
            },
        })
    }
}

fn var(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}
