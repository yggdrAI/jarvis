//! Commands for managing paired devices. They work on the database directly, so
//! being able to run them is what proves that someone is the user.

use std::error::Error;

use jarvis_memory::{PAIRING_CODE_LIFETIME, Store, now_ms};
use uuid::Uuid;

use crate::auth;

const USAGE: &str = "\
Usage: jarvis-api [COMMAND]

Without a command, starts the API.

Commands:
  pair            Show a one-time code for pairing a browser or app
  devices         List paired devices
  revoke <ID>     End a device's access
  revoke --all    End every device's access";

pub enum Command {
    Serve,
    Help,
    Pair,
    Devices,
    Revoke(Uuid),
    RevokeAll,
}

impl Command {
    pub fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let args: Vec<String> = args.collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args[..] {
            [] => Ok(Self::Serve),
            ["help" | "-h" | "--help"] => Ok(Self::Help),
            ["pair"] => Ok(Self::Pair),
            ["devices"] => Ok(Self::Devices),
            ["revoke", "--all"] => Ok(Self::RevokeAll),
            ["revoke", id] => id
                .parse()
                .map(Self::Revoke)
                .map_err(|_| format!("Not a device ID: {id}")),
            _ => Err(format!("Unknown command.\n\n{USAGE}")),
        }
    }
}

pub fn print_usage() {
    println!("{USAGE}");
}

pub async fn pair(store: &Store) -> Result<(), Box<dyn Error>> {
    let code = auth::new_pairing_code(store).await?;
    println!("Pairing code: {code}");
    println!(
        "Works once, for the next {} minutes. Enter it only in JARVIS.",
        PAIRING_CODE_LIFETIME / 60_000
    );
    Ok(())
}

pub async fn devices(store: &Store) -> Result<(), Box<dyn Error>> {
    let now = now_ms();
    let devices = store.devices(now).await?;
    if devices.is_empty() {
        println!("No paired devices.");
    }
    for device in devices {
        let days = (device.access_ends_at() - now) / (24 * 60 * 60 * 1000);
        println!(
            "{}  {}  (access ends in {days} days if unused)",
            device.id, device.name
        );
    }
    Ok(())
}

pub async fn revoke(store: &Store, id: Uuid) -> Result<(), Box<dyn Error>> {
    if !store.revoke(id).await? {
        return Err("No paired device has that ID.".into());
    }
    println!("Access revoked.");
    Ok(())
}

pub async fn revoke_all(store: &Store) -> Result<(), Box<dyn Error>> {
    println!("Devices revoked: {}", store.revoke_all().await?);
    Ok(())
}
