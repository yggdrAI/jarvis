//! Hyprland's control socket.

use std::{env, path::PathBuf, time::Duration};

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time,
};

use crate::{Desktop, Error, Monitor, Window, Workspace};

const REPLY_TIME: Duration = Duration::from_secs(3);
const MAX_REPLY_BYTES: u64 = 4 * 1024 * 1024;

/// The session JARVIS was started in, or else any that is running, because
/// JARVIS can outlive a session or be started outside of one.
async fn connect() -> Result<UnixStream, Error> {
    let missing = || Error::Unavailable("Hyprland is not running.".into());
    let runtime = env::var_os("XDG_RUNTIME_DIR").ok_or_else(missing)?;
    let sessions = PathBuf::from(runtime).join("hypr");
    if let Some(own) = env::var_os("HYPRLAND_INSTANCE_SIGNATURE")
        && let Ok(stream) = UnixStream::connect(sessions.join(own).join(".socket.sock")).await
    {
        return Ok(stream);
    }
    for session in std::fs::read_dir(sessions)
        .map_err(|_| missing())?
        .flatten()
    {
        if let Ok(stream) = UnixStream::connect(session.path().join(".socket.sock")).await {
            return Ok(stream);
        }
    }
    Err(missing())
}

async fn send(request: &str) -> Result<String, Error> {
    let exchange = async {
        let mut stream = connect().await?;
        let mut reply = Vec::new();
        let failed = |e: std::io::Error| Error::Failed(format!("Hyprland: {e}"));
        stream.write_all(request.as_bytes()).await.map_err(failed)?;
        stream
            .take(MAX_REPLY_BYTES)
            .read_to_end(&mut reply)
            .await
            .map_err(failed)?;
        Ok(String::from_utf8_lossy(&reply).into_owned())
    };
    time::timeout(REPLY_TIME, exchange)
        .await
        .unwrap_or(Err(Error::TimedOut))
}

async fn query<T: DeserializeOwned>(what: &str) -> Result<T, Error> {
    let reply = send(&format!("j/{what}")).await?;
    serde_json::from_str(&reply).map_err(|e| Error::Failed(format!("Hyprland {what}: {e}")))
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMonitor {
    name: String,
    description: String,
    width: i64,
    height: i64,
    refresh_rate: f64,
    active_workspace: Named,
    focused: bool,
}

#[derive(Deserialize)]
struct RawWorkspace {
    name: String,
    monitor: String,
    windows: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawWindow {
    address: String,
    mapped: bool,
    class: String,
    title: String,
    workspace: Named,
    #[serde(rename = "focusHistoryID")]
    focus_history: i64,
    pid: i32,
}

pub async fn desktop() -> Result<Desktop, Error> {
    let (monitors, workspaces, windows) = tokio::try_join!(
        query::<Vec<RawMonitor>>("monitors"),
        query::<Vec<RawWorkspace>>("workspaces"),
        query::<Vec<RawWindow>>("clients"),
    )?;
    Ok(arrange(monitors, workspaces, windows))
}

fn arrange(
    monitors: Vec<RawMonitor>,
    workspaces: Vec<RawWorkspace>,
    mut windows: Vec<RawWindow>,
) -> Desktop {
    // Most recently used first.
    windows.sort_by_key(|window| window.focus_history);
    let mut workspaces: Vec<Workspace> = workspaces
        .into_iter()
        .map(|w| Workspace {
            active: monitors.iter().any(|m| m.active_workspace.name == w.name),
            name: w.name,
            monitor: w.monitor,
            windows: w.windows,
        })
        .collect();
    // Numbered ones in order, then the named ones.
    workspaces.sort_by_key(|w| (w.name.parse().unwrap_or(u32::MAX), w.name.clone()));
    Desktop {
        monitors: monitors
            .into_iter()
            .map(|m| Monitor {
                name: m.name,
                description: m.description,
                width: m.width,
                height: m.height,
                refresh_hz: m.refresh_rate.round(),
                workspace: m.active_workspace.name,
                focused: m.focused,
            })
            .collect(),
        workspaces,
        windows: windows
            .into_iter()
            .filter(|w| w.mapped)
            .map(|w| Window {
                address: w.address,
                app: w.class,
                title: w.title,
                workspace: w.workspace.name,
                focused: w.focus_history == 0,
                pid: w.pid,
            })
            .collect(),
    }
}

/// What can be asked for. Written in the language that Hyprland is configured
/// in, which is Lua since 0.55, and its own before.
enum Dispatch<'a> {
    Focus(&'a str),
    Close(&'a str),
    Move(&'a str, u32),
    Switch(u32),
}

impl Dispatch<'_> {
    /// Addresses must have been through `check`, as Lua is a whole language.
    fn command(&self, lua: bool) -> String {
        match (self, lua) {
            (Self::Focus(a), true) => format!("hl.dsp.focus({{ window = \"address:{a}\" }})"),
            (Self::Focus(a), false) => format!("focuswindow address:{a}"),
            (Self::Close(a), true) => {
                format!("hl.dsp.window.close({{ window = \"address:{a}\" }})")
            }
            (Self::Close(a), false) => format!("closewindow address:{a}"),
            (Self::Move(a, n), true) => format!(
                "hl.dsp.window.move({{ workspace = {n}, follow = false, window = \"address:{a}\" }})"
            ),
            (Self::Move(a, n), false) => format!("movetoworkspacesilent {n},address:{a}"),
            (Self::Switch(n), true) => format!("hl.dsp.focus({{ workspace = {n} }})"),
            (Self::Switch(n), false) => format!("workspace {n}"),
        }
    }

    async fn send(&self) -> Result<(), Error> {
        if let Self::Focus(address) | Self::Close(address) | Self::Move(address, _) = self {
            check(address)?;
        }
        // Older versions do not know this request.
        let lua = send("j/status").await?.contains("\"lua\"");
        let reply = send(&format!("dispatch {}", self.command(lua))).await?;
        match reply.trim() {
            "ok" => Ok(()),
            error => Err(Error::Failed(format!("Hyprland: {error}"))),
        }
    }
}

fn check(address: &str) -> Result<(), Error> {
    let digits = address.strip_prefix("0x").unwrap_or_default();
    if digits.is_empty() || digits.len() > 16 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid("That is not a window address.".into()));
    }
    Ok(())
}

pub async fn focus(address: &str) -> Result<Value, Error> {
    Dispatch::Focus(address).send().await?;
    Ok(json!({"focused": address}))
}

pub async fn move_to(address: &str, workspace: u32) -> Result<Value, Error> {
    Dispatch::Move(address, workspace).send().await?;
    Ok(json!({"moved_to_workspace": workspace}))
}

pub async fn switch(workspace: u32) -> Result<Value, Error> {
    Dispatch::Switch(workspace).send().await?;
    Ok(json!({"workspace": workspace}))
}

/// Asks windows to close. Apps may refuse, for example to offer saving.
pub async fn close(addresses: &[String]) -> Result<Value, Error> {
    for address in addresses {
        Dispatch::Close(address).send().await?;
    }
    still_open(addresses).await
}

/// Gives windows a moment to go away, and says how many did not.
pub async fn still_open(addresses: &[String]) -> Result<Value, Error> {
    let mut open = addresses.len();
    for _ in 0..10 {
        time::sleep(Duration::from_millis(200)).await;
        let windows = desktop().await?.windows;
        open = windows
            .iter()
            .filter(|window| addresses.contains(&window.address))
            .count();
        if open == 0 {
            break;
        }
    }
    Ok(json!({
        "windows_closed": addresses.len() - open,
        "windows_still_open": open,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_get_into_commands() {
        assert!(check("0x55b6fe18bae0").is_ok());
        for bad in [
            "",
            "0x",
            "55b6",
            "0x1\" }) os.execute(\"ls",
            "0x1 ;",
            "0x12345678901234567",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        let close = Dispatch::Close("0xa");
        assert_eq!(
            close.command(true),
            "hl.dsp.window.close({ window = \"address:0xa\" })"
        );
        assert_eq!(close.command(false), "closewindow address:0xa");
    }

    #[test]
    fn arranges_what_hyprland_reports() {
        let monitors = json!([{"name": "eDP-1", "description": "LG", "width": 1920,
            "height": 1080, "refreshRate": 165.004, "activeWorkspace": {"name": "2"},
            "focused": true}]);
        let workspaces = json!([
            {"name": "special:min", "monitor": "eDP-1", "windows": 1},
            {"name": "10", "monitor": "eDP-1", "windows": 0},
            {"name": "2", "monitor": "eDP-1", "windows": 1},
        ]);
        let window = |address: &str, focus: i64, mapped: bool| {
            json!({"address": address, "mapped": mapped, "class": "kitty", "title": "t",
                "workspace": {"name": "2"}, "focusHistoryID": focus, "pid": 1, "extra": []})
        };
        let windows = json!([
            window("0x1", 1, true),
            window("0x2", 0, true),
            window("0x3", 2, false),
        ]);
        let desktop = arrange(
            serde_json::from_value(monitors).unwrap(),
            serde_json::from_value(workspaces).unwrap(),
            serde_json::from_value(windows).unwrap(),
        );
        let names: Vec<_> = desktop.workspaces.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["2", "10", "special:min"]);
        assert!(desktop.workspaces[0].active);
        assert_eq!(desktop.monitors[0].refresh_hz, 165.0);
        assert_eq!(desktop.windows.len(), 2);
        assert_eq!(desktop.windows[0].address, "0x2");
        assert!(desktop.windows[0].focused);
    }
}
