//! The user's own systemd manager. System services are out of reach.

use std::time::Duration;

use serde_json::{Value as Json, json};
use tokio::time;
use zbus::{OwnedObjectPath, Variant};

use super::bus::{self, Bus};
use crate::{Error, Service, ServiceAction};

const MANAGER: (&str, &str, &str) = (
    "org.freedesktop.systemd1",
    "/org/freedesktop/systemd1",
    "org.freedesktop.systemd1.Manager",
);

type Unit = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

async fn find(session: &Bus, pattern: &str) -> Result<Vec<Service>, Error> {
    let states: [&str; 0] = [];
    let patterns = [pattern];
    let body = (states.as_slice(), patterns.as_slice());
    let reply = bus::call(
        &session.session().await?,
        MANAGER,
        "ListUnitsByPatterns",
        &body,
    )
    .await?;
    let units: Vec<Unit> = reply
        .body()
        .deserialize()
        .map_err(|e| Error::Failed(format!("systemd: {e}")))?;
    Ok(units
        .into_iter()
        // Units that others merely mention are listed too.
        .filter(|(_, _, load, ..)| load == "loaded")
        .map(|(name, description, _, state, ..)| Service {
            name,
            description,
            state,
            protected: false,
        })
        .collect())
}

pub async fn list(session: &Bus) -> Result<Vec<Service>, Error> {
    let mut services = find(session, "*.service").await?;
    services.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(services)
}

pub async fn control(session: &Bus, name: &str, action: ServiceAction) -> Result<Json, Error> {
    let method = match action {
        ServiceAction::Start => "StartUnit",
        ServiceAction::Stop => "StopUnit",
        ServiceAction::Restart => "RestartUnit",
    };
    let bus = session.session().await?;
    bus::call(&bus, MANAGER, method, &(name, "replace")).await?;
    // The call only queues the change.
    let mut state = String::new();
    for _ in 0..25 {
        time::sleep(Duration::from_millis(200)).await;
        let services = list(session).await?;
        let service = services.into_iter().find(|service| service.name == name);
        state = service.map_or_else(|| "inactive".into(), |service| service.state);
        if !matches!(state.as_str(), "activating" | "deactivating" | "reloading") {
            break;
        }
    }
    Ok(json!({"service": name, "state": state}))
}

/// Runs a program as a unit of its own, like the desktop does. It keeps running
/// when JARVIS stops, and is not counted as part of it.
pub async fn start_program(
    session: &Bus,
    unit: &str,
    description: &str,
    command: &[String],
) -> Result<(), Error> {
    let exec = vec![(command[0].clone(), command.to_vec(), false)];
    // The manager usually knows these, but not in every setup.
    let environment: Vec<String> = [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "HYPRLAND_INSTANCE_SIGNATURE",
    ]
    .iter()
    .filter_map(|name| Some(format!("{name}={}", std::env::var(name).ok()?)))
    .collect();
    let properties = vec![
        ("Description", Variant::from(description)),
        ("ExecStart", Variant::from(exec)),
        ("Environment", Variant::from(environment)),
        ("Slice", Variant::from("app.slice")),
        ("CollectMode", Variant::from("inactive-or-failed")),
    ];
    let auxiliary: Vec<(&str, Vec<(&str, Variant<'_>)>)> = Vec::new();
    bus::call(
        &session.session().await?,
        MANAGER,
        "StartTransientUnit",
        &(unit, "fail", properties, auxiliary),
    )
    .await?;
    Ok(())
}
