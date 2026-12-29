use std::path::Path;

use futures_util::{FutureExt, future::BoxFuture};
use serde::Serialize;
use serde_json::Value;

use crate::{Action, Error};

pub type Reply<'a, T> = BoxFuture<'a, Result<T, Error>>;

fn missing<'a, T: Send + 'a>(what: &str) -> Reply<'a, T> {
    let error = Error::Unavailable(format!("{what} not supported on this system."));
    async { Err(error) }.boxed()
}

/// An operating system. Whatever an adapter does not implement is reported as
/// unavailable, so a new one can start small.
///
/// Callers go through `Tools`, which has checked every `Action`.
pub trait Platform: Send + Sync {
    fn hardware(&self) -> Reply<'_, Hardware> {
        missing("Hardware monitoring is")
    }
    fn apps(&self) -> Reply<'_, Vec<App>> {
        missing("Listing applications is")
    }
    fn desktop(&self) -> Reply<'_, Desktop> {
        missing("Window control is")
    }
    fn audio(&self) -> Reply<'_, Audio> {
        missing("Audio control is")
    }
    fn network(&self) -> Reply<'_, Network> {
        missing("Network control is")
    }
    fn services(&self) -> Reply<'_, Vec<Service>> {
        missing("Service management is")
    }
    /// Returns what is known about the outcome.
    fn act<'a>(&'a self, _action: &'a Action) -> Reply<'a, Value> {
        missing("This action is")
    }
    /// Moves a file or folder to where the user can restore it from.
    fn trash<'a>(&'a self, _path: &'a Path) -> Reply<'a, ()> {
        missing("The trash is")
    }
}

/// A system without an adapter.
pub struct Unsupported;

impl Platform for Unsupported {}

/// Fields are absent when the hardware is, or cannot be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Hardware {
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Vec<Gpu>,
    pub disks: Vec<Disk>,
    pub battery: Option<Battery>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Cpu {
    pub name: String,
    pub threads: usize,
    pub usage_percent: Option<f64>,
    pub temperature_c: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Memory {
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Gpu {
    pub name: String,
    /// Powered down. Reading more would wake it up and drain the battery.
    pub asleep: bool,
    pub usage_percent: Option<f64>,
    pub memory_used_bytes: Option<u64>,
    pub memory_total_bytes: Option<u64>,
    pub temperature_c: Option<f64>,
    pub power_watts: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Disk {
    pub mount: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Battery {
    pub percent: f64,
    /// "charging", "discharging", "full", "not charging" or "unknown".
    pub state: &'static str,
    /// Until empty or full, whichever it is heading for.
    pub minutes_left: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Addresses of its open windows.
    pub windows: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Desktop {
    pub monitors: Vec<Monitor>,
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<Window>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Monitor {
    pub name: String,
    pub description: String,
    pub width: i64,
    pub height: i64,
    pub refresh_hz: f64,
    pub workspace: String,
    pub focused: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Workspace {
    pub name: String,
    pub monitor: String,
    pub windows: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Window {
    pub address: String,
    pub app: String,
    pub title: String,
    pub workspace: String,
    pub focused: bool,
    #[serde(skip)]
    pub pid: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Audio {
    pub output: Option<AudioDevice>,
    pub input: Option<AudioDevice>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AudioDevice {
    pub name: String,
    pub volume_percent: u32,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Network {
    /// "full", "limited", "portal", "none" or "unknown".
    pub connectivity: &'static str,
    pub connection: Option<Connection>,
    pub vpn: bool,
    /// Absent without a Wi-Fi adapter.
    pub wifi: Option<Wifi>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Connection {
    pub name: String,
    /// "wifi", "ethernet" or whatever else the system calls it.
    pub kind: String,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Wifi {
    pub enabled: bool,
    pub network: Option<String>,
    pub signal_percent: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Service {
    pub name: String,
    pub description: String,
    /// "active", "inactive", "failed", "activating" and so on.
    pub state: String,
    /// JARVIS refuses to touch it. Set by `Tools`, not by adapters.
    pub protected: bool,
}
