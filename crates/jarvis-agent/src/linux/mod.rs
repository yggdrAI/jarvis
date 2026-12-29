//! Linux, through the interfaces its services offer. Anything that is not
//! running or not installed is reported as unavailable.

mod apps;
mod audio;
mod bus;
mod hardware;
mod hyprland;
mod network;
mod services;

use std::{path::Path, process::Stdio, time::Duration};

use serde_json::Value;
use tokio::{process::Command, time};

use crate::{
    Action, App, Audio, Desktop, Error, Hardware, Network, Platform, Service,
    platform::Reply as Answer,
};
use bus::Bus;

const COMMAND_TIME: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Linux {
    system: Bus,
    session: Bus,
    monitor: hardware::Monitor,
}

impl Platform for Linux {
    fn hardware(&self) -> Answer<'_, Hardware> {
        Box::pin(self.monitor.read(&self.system))
    }

    fn apps(&self) -> Answer<'_, Vec<App>> {
        Box::pin(async {
            // Without a compositor to ask, apps can still be listed and started.
            let windows = hyprland::desktop().await.map(|d| d.windows);
            crate::tools::blocking(move || Ok(apps::list(&windows.unwrap_or_default()))).await
        })
    }

    fn desktop(&self) -> Answer<'_, Desktop> {
        Box::pin(hyprland::desktop())
    }

    fn audio(&self) -> Answer<'_, Audio> {
        Box::pin(audio::read())
    }

    fn network(&self) -> Answer<'_, Network> {
        Box::pin(network::read(&self.system))
    }

    fn services(&self) -> Answer<'_, Vec<Service>> {
        Box::pin(services::list(&self.session))
    }

    fn act<'a>(&'a self, action: &'a Action) -> Answer<'a, Value> {
        Box::pin(async move {
            match action {
                Action::LaunchApp { app_id } => apps::launch(&self.session, app_id).await,
                Action::QuitApp { app_id, force } => apps::quit(app_id, *force).await,
                Action::FocusWindow { address } => hyprland::focus(address).await,
                Action::CloseWindow { address } => {
                    hyprland::close(std::slice::from_ref(address)).await
                }
                Action::MoveWindow { address, workspace } => {
                    hyprland::move_to(address, *workspace).await
                }
                Action::SwitchWorkspace { workspace } => hyprland::switch(*workspace).await,
                Action::SetVolume { device, percent } => audio::volume(*device, *percent).await,
                Action::SetMute { device, muted } => audio::mute(*device, *muted).await,
                Action::SetWifi { enabled } => network::set_wifi(&self.system, *enabled).await,
                Action::ControlService { service, action } => {
                    services::control(&self.session, service, *action).await
                }
                Action::Notify { title, body } => bus::notify(&self.session, title, body).await,
            }
        })
    }

    fn trash<'a>(&'a self, path: &'a Path) -> Answer<'a, ()> {
        Box::pin(async move {
            // Knows about trash folders on other disks. The path is absolute,
            // so it cannot be taken for an option.
            let path = path
                .to_str()
                .ok_or_else(|| Error::Invalid("The file name is not valid text.".into()))?;
            match run("gio", &["trash", path]).await {
                Ok(_) => Ok(()),
                Err(Error::Failed(detail)) if detail.contains("not supported") => Err(
                    Error::Unavailable("There is no trash where this file is.".into()),
                ),
                Err(error) => Err(error),
            }
        })
    }
}

/// Runs a program chosen here, never by a model. No shell is involved, so
/// arguments are only ever arguments.
async fn run(program: &'static str, arguments: &[&str]) -> Result<String, Error> {
    let output = Command::new(program)
        .args(arguments)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = time::timeout(COMMAND_TIME, output)
        .await
        .map_err(|_| Error::TimedOut)?
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                Error::Unavailable(format!("This needs `{program}`, which is not installed."))
            }
            _ => Error::Failed(format!("{program}: {error}")),
        })?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Failed(format!("{program}: {}", detail.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Read-only, except for one that sets the volume to what it already is.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::AudioTarget;

    /// Fails for anything but success or a missing service.
    fn available<T>(what: &str, result: Result<T, Error>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(Error::Unavailable(reason)) => {
                eprintln!("skipped {what}: {reason}");
                None
            }
            Err(error) => panic!("{what}: {error}"),
        }
    }

    #[tokio::test]
    async fn reads_this_computer() {
        let linux = Linux::default();
        let hardware = linux.hardware().await.unwrap();
        assert!(hardware.cpu.threads > 0);
        assert!((0.0..=100.0).contains(&hardware.cpu.usage_percent.unwrap()));
        assert!(hardware.memory.used_bytes < hardware.memory.total_bytes);
        assert!(hardware.disks.iter().all(|d| d.used_bytes <= d.total_bytes));

        available("desktop", linux.desktop().await);
        available("audio", linux.audio().await);
        available("network", linux.network().await);
        available("services", linux.services().await);
        available("apps", linux.apps().await);
    }

    /// Changes nothing, but needs a desktop session, so it is run by hand:
    /// `cargo test -p jarvis-agent -- --ignored`
    #[tokio::test]
    #[ignore = "talks to the real desktop"]
    async fn repeats_the_current_state() {
        let linux = Linux::default();
        let audio = linux.audio().await.unwrap().output.unwrap();
        let action = Action::SetVolume {
            device: AudioTarget::Output,
            percent: audio.volume_percent,
        };
        linux.act(&action).await.unwrap();
        assert_eq!(linux.audio().await.unwrap().output.unwrap(), audio);

        let desktop = linux.desktop().await.unwrap();
        if let Some(workspace) = desktop
            .monitors
            .iter()
            .find(|m| m.focused)
            .and_then(|m| m.workspace.parse().ok())
        {
            let action = Action::SwitchWorkspace { workspace };
            linux.act(&action).await.unwrap();
        }
    }
}
