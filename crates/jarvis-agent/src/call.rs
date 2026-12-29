//! The tools, as data. Everything a model or a client can ask for is one of
//! these types, so nothing else can be asked for.

pub use jarvis_memory::ToolOrigin as Origin;
use jarvis_memory::ToolRisk;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::Error;

const MAX_TEXT_CHARS: usize = 500;
const MAX_PATH_CHARS: usize = 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Query(Query),
    Act(Action),
    File(FileAction),
}

/// Changes nothing.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Query {
    SystemStatus {},
    ListWindows {},
    FindApps { query: String },
    AudioStatus {},
    NetworkStatus {},
    ListServices { query: Option<String> },
    SearchFiles { query: String },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Action {
    LaunchApp {
        app_id: String,
    },
    QuitApp {
        app_id: String,
        /// Ends its processes instead of asking its windows to close.
        #[serde(default)]
        force: bool,
    },
    FocusWindow {
        address: String,
    },
    CloseWindow {
        address: String,
    },
    MoveWindow {
        address: String,
        workspace: u32,
    },
    SwitchWorkspace {
        workspace: u32,
    },
    SetVolume {
        device: AudioTarget,
        percent: u32,
    },
    SetMute {
        device: AudioTarget,
        muted: bool,
    },
    SetWifi {
        enabled: bool,
    },
    ControlService {
        service: String,
        action: ServiceAction,
    },
    Notify {
        title: String,
        #[serde(default)]
        body: String,
    },
}

/// Paths are as given. `Files` decides whether they are allowed.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum FileAction {
    CreateFolder { path: String },
    MoveFile { from: String, to: String },
    TrashFile { path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioTarget {
    Output,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}

impl AudioTarget {
    pub fn name(self) -> &'static str {
        match self {
            Self::Output => "speaker",
            Self::Input => "microphone",
        }
    }
}

impl Call {
    pub fn parse(name: &str, arguments: &Value) -> Result<Self, Error> {
        // Some models leave the arguments out when there are none.
        let arguments = match arguments {
            Value::Null => json!({}),
            other => other.clone(),
        };
        let (_, _, _, kind) = TOOLS
            .iter()
            .find(|(known, ..)| *known == name)
            .ok_or_else(|| Error::NotFound("There is no such tool.".into()))?;
        let call = json!({"name": name, "arguments": arguments});
        let call = match kind {
            Kind::Query => Self::Query(read(call)?),
            Kind::Act => Self::Act(read(call)?),
            Kind::File => Self::File(read(call)?),
        };
        call.check()?;
        Ok(call)
    }

    /// Limits that the types cannot express.
    fn check(&self) -> Result<(), Error> {
        let text = |name: &str, value: &str, max: usize, required: bool| {
            if required && value.trim().is_empty() {
                return Err(Error::Invalid(format!("`{name}` cannot be empty.")));
            }
            if value.chars().count() > max || value.contains('\0') {
                return Err(Error::Invalid(format!(
                    "`{name}` can be at most {max} characters."
                )));
            }
            Ok(())
        };
        let workspace = |number: u32| match number {
            1..=99 => Ok(()),
            _ => Err(Error::Invalid("`workspace` must be from 1 to 99.".into())),
        };
        match self {
            Self::Query(Query::FindApps { query }) => text("query", query, 100, false),
            Self::Query(Query::SearchFiles { query }) => text("query", query, 100, true),
            Self::Act(Action::MoveWindow { workspace: n, .. })
            | Self::Act(Action::SwitchWorkspace { workspace: n }) => workspace(*n),
            Self::Act(Action::SetVolume { percent, .. }) if *percent > 100 => {
                Err(Error::Invalid("`percent` must be from 0 to 100.".into()))
            }
            Self::Act(Action::Notify { title, body }) => {
                text("title", title, 100, true)?;
                text("body", body, MAX_TEXT_CHARS, false)
            }
            Self::File(FileAction::CreateFolder { path } | FileAction::TrashFile { path }) => {
                text("path", path, MAX_PATH_CHARS, true)
            }
            Self::File(FileAction::MoveFile { from, to }) => {
                text("from", from, MAX_PATH_CHARS, true)?;
                text("to", to, MAX_PATH_CHARS, true)
            }
            _ => Ok(()),
        }
    }

    pub fn risk(&self) -> ToolRisk {
        match self {
            Self::Query(_) => ToolRisk::ReadOnly,
            Self::Act(
                Action::QuitApp { .. }
                | Action::CloseWindow { .. }
                | Action::ControlService {
                    action: ServiceAction::Stop | ServiceAction::Restart,
                    ..
                },
            )
            | Self::File(FileAction::TrashFile { .. }) => ToolRisk::Destructive,
            Self::Act(_) | Self::File(_) => ToolRisk::Reversible,
        }
    }

    /// Whether the user has to confirm. Pressing a button is enough for what
    /// can be undone. A model must also ask before touching files, services or
    /// the network, and before listening.
    pub fn needs_approval(&self, origin: Origin) -> bool {
        match self.risk() {
            ToolRisk::ReadOnly => false,
            ToolRisk::Destructive => true,
            ToolRisk::Reversible => {
                origin == Origin::Model
                    && matches!(
                        self,
                        Self::File(_)
                            | Self::Act(
                                Action::ControlService { .. }
                                    | Action::SetWifi { .. }
                                    | Action::SetMute {
                                        device: AudioTarget::Input,
                                        muted: false,
                                    }
                            )
                    )
            }
        }
    }
}

fn read<T: DeserializeOwned>(call: Value) -> Result<T, Error> {
    // The message names fields and expected types, which a model can act on.
    serde_json::from_value(call).map_err(|e| Error::Invalid(format!("Invalid arguments: {e}.")))
}

#[derive(Clone, Copy)]
enum Kind {
    Query,
    Act,
    File,
}

/// Name, description, parameters as `name[?]:type` and kind. A model reads all
/// of this before every reply, so it is kept short.
const TOOLS: &[(&str, &str, &str, Kind)] = &[
    (
        "system_status",
        "CPU, GPU, memory, disk, temperatures and battery",
        "",
        Kind::Query,
    ),
    (
        "list_windows",
        "Open windows with their addresses, workspaces and monitors",
        "",
        Kind::Query,
    ),
    (
        "find_apps",
        "Find installed apps and their app_id. Empty query lists running apps",
        "query:string",
        Kind::Query,
    ),
    (
        "audio_status",
        "Volume and mute state of speakers and microphone",
        "",
        Kind::Query,
    ),
    (
        "network_status",
        "Internet connection and Wi-Fi",
        "",
        Kind::Query,
    ),
    (
        "list_services",
        "The user's systemd services. Without a query, only running and failed ones",
        "query?:string",
        Kind::Query,
    ),
    (
        "search_files",
        "Find files and folders in the user's folders by words in the name",
        "query:string",
        Kind::Query,
    ),
    (
        "launch_app",
        "Start an app. Get app_id from find_apps",
        "app_id:string",
        Kind::Act,
    ),
    (
        "quit_app",
        "Close all windows of an app. force ends it without saving",
        "app_id:string,force?:boolean",
        Kind::Act,
    ),
    (
        "focus_window",
        "Bring a window to the front. Get address from list_windows",
        "address:string",
        Kind::Act,
    ),
    (
        "close_window",
        "Close one window. Get address from list_windows",
        "address:string",
        Kind::Act,
    ),
    (
        "move_window",
        "Move a window to a workspace",
        "address:string,workspace:integer",
        Kind::Act,
    ),
    (
        "switch_workspace",
        "Show a workspace",
        "workspace:integer",
        Kind::Act,
    ),
    (
        "set_volume",
        "Set the volume, 0 to 100",
        "device:output|input,percent:integer",
        Kind::Act,
    ),
    (
        "set_mute",
        "Mute or unmute speakers (output) or microphone (input)",
        "device:output|input,muted:boolean",
        Kind::Act,
    ),
    (
        "set_wifi",
        "Turn Wi-Fi on or off",
        "enabled:boolean",
        Kind::Act,
    ),
    (
        "control_service",
        "Start, stop or restart one of the user's systemd services",
        "service:string,action:start|stop|restart",
        Kind::Act,
    ),
    (
        "notify",
        "Show a desktop notification",
        "title:string,body?:string",
        Kind::Act,
    ),
    (
        "create_folder",
        "Create a folder, for example ~/Documents/Taxes",
        "path:string",
        Kind::File,
    ),
    (
        "move_file",
        "Move or rename a file or folder. Never overwrites",
        "from:string,to:string",
        Kind::File,
    ),
    (
        "trash_file",
        "Move a file or folder to the trash",
        "path:string",
        Kind::File,
    ),
];

/// The tools in the JSON schema form that model providers expect.
pub fn specs(only_queries: bool) -> Vec<jarvis_core::ToolSpec> {
    TOOLS
        .iter()
        .filter(|(.., kind)| !only_queries || matches!(kind, Kind::Query))
        .map(|(name, description, parameters, _)| {
            let mut properties = serde_json::Map::new();
            let mut required = Vec::new();
            for parameter in parameters.split(',').filter(|p| !p.is_empty()) {
                let (name, kind) = parameter.split_once(':').expect("parameters have types");
                if !name.ends_with('?') {
                    required.push(name);
                }
                let schema = if kind.contains('|') {
                    json!({"type": "string", "enum": kind.split('|').collect::<Vec<_>>()})
                } else {
                    json!({"type": kind})
                };
                properties.insert(name.trim_end_matches('?').to_owned(), schema);
            }
            jarvis_core::ToolSpec {
                name: (*name).to_owned(),
                description: (*description).to_owned(),
                parameters: json!({
                    "type": "object",
                    "properties": properties,
                    "required": required,
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid value for a parameter, going by its schema alone.
    fn example(name: &str, schema: &Value) -> Value {
        match (&schema["enum"][0], schema["type"].as_str().unwrap()) {
            (Value::String(first), _) => json!(first),
            (_, "integer") => json!(5),
            (_, "boolean") => json!(true),
            _ => json!(format!("some {name}")),
        }
    }

    #[test]
    fn schemas_match_the_types() {
        for spec in specs(false) {
            let properties = spec.parameters["properties"].as_object().unwrap();
            let all: serde_json::Map<_, _> = properties
                .iter()
                .map(|(name, schema)| (name.clone(), example(name, schema)))
                .collect();
            Call::parse(&spec.name, &json!(all)).unwrap();

            let required = spec.parameters["required"].as_array().unwrap();
            for name in properties.keys() {
                let mut fewer = all.clone();
                fewer.remove(name);
                assert_eq!(
                    Call::parse(&spec.name, &json!(fewer)).is_err(),
                    required.contains(&json!(name)),
                    "{} without {name}",
                    spec.name
                );
            }
            let mut more = all;
            more.insert("extra".into(), json!(1));
            assert!(Call::parse(&spec.name, &json!(more)).is_err());
        }
    }

    #[test]
    fn rejects_what_is_out_of_range_or_unknown() {
        for (name, arguments) in [
            ("run_shell", json!({"command": "ls"})),
            ("set_volume", json!({"device": "output", "percent": 101})),
            ("set_volume", json!({"device": "output", "percent": -1})),
            ("set_volume", json!({"device": "@X@; ls", "percent": 1})),
            ("switch_workspace", json!({"workspace": 0})),
            ("search_files", json!({"query": " "})),
            ("trash_file", json!({"path": "a\0b"})),
            ("notify", json!({"title": "x".repeat(101)})),
            ("system_status", json!([1])),
        ] {
            assert!(Call::parse(name, &arguments).is_err(), "{name} {arguments}");
        }
        assert!(Call::parse("system_status", &Value::Null).is_ok());
    }

    #[test]
    fn asks_before_anything_sensitive() {
        let asks = |name, arguments, origin| {
            Call::parse(name, &arguments)
                .unwrap()
                .needs_approval(origin)
        };
        use Origin::{Model, User};
        let trash = json!({"path": "~/a"});
        assert!(asks("trash_file", trash.clone(), User));
        assert!(asks("trash_file", trash, Model));
        assert!(asks("close_window", json!({"address": "0x1"}), User));
        let stop = json!({"service": "a.service", "action": "stop"});
        assert!(asks("control_service", stop, User));
        let start = json!({"service": "a.service", "action": "start"});
        assert!(!asks("control_service", start.clone(), User));
        assert!(asks("control_service", start, Model));
        let listen = json!({"device": "input", "muted": false});
        assert!(asks("set_mute", listen, Model));
        let mute = json!({"device": "input", "muted": true});
        assert!(!asks("set_mute", mute, Model));
        assert!(!asks("system_status", json!({}), Model));
    }
}
