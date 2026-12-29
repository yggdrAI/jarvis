//! NetworkManager.

use serde_json::{Value as Json, json};
use zbus::{OwnedObjectPath, Variant};

use super::bus::{self, Bus};
use crate::{Connection, Error, Network, Wifi};

const NAME: &str = "org.freedesktop.NetworkManager";
const ROOT: (&str, &str, &str) = (
    NAME,
    "/org/freedesktop/NetworkManager",
    "org.freedesktop.NetworkManager",
);

pub async fn read(system: &Bus) -> Result<Network, Error> {
    let bus = system.system().await?;
    let mut root = bus::properties(&bus, ROOT).await?;
    let has_wifi = bus::get::<Vec<OwnedObjectPath>>(&mut root, "Devices");
    let mut wifi_adapter = false;
    for device in has_wifi.unwrap_or_default() {
        let device = (
            NAME,
            device.as_str(),
            "org.freedesktop.NetworkManager.Device",
        );
        // One may have been unplugged since.
        if let Ok(mut device) = bus::properties(&bus, device).await {
            wifi_adapter |= bus::get::<u32>(&mut device, "DeviceType") == Some(2);
        }
    }

    let mut network = Network {
        connectivity: match bus::get::<u32>(&mut root, "Connectivity") {
            Some(1) => "none",
            Some(2) => "portal",
            Some(3) => "limited",
            Some(4) => "full",
            _ => "unknown",
        },
        wifi: wifi_adapter.then(|| Wifi {
            enabled: bus::get(&mut root, "WirelessEnabled").unwrap_or(false),
            ..Wifi::default()
        }),
        ..Network::default()
    };

    let active = bus::get::<Vec<OwnedObjectPath>>(&mut root, "ActiveConnections");
    let primary = bus::get::<OwnedObjectPath>(&mut root, "PrimaryConnection");
    for path in active.unwrap_or_default() {
        let object = (
            NAME,
            path.as_str(),
            "org.freedesktop.NetworkManager.Connection.Active",
        );
        let Ok(mut connection) = bus::properties(&bus, object).await else {
            continue;
        };
        let kind: String = bus::get(&mut connection, "Type").unwrap_or_default();
        network.vpn |= bus::get(&mut connection, "Vpn").unwrap_or(false) || kind == "wireguard";
        if kind == "802-11-wireless"
            && let Some(wifi) = &mut network.wifi
            && let Some(point) = bus::get::<OwnedObjectPath>(&mut connection, "SpecificObject")
        {
            let point = (
                NAME,
                point.as_str(),
                "org.freedesktop.NetworkManager.AccessPoint",
            );
            if let Ok(mut point) = bus::properties(&bus, point).await {
                wifi.network = bus::get::<Vec<u8>>(&mut point, "Ssid")
                    .map(|name| String::from_utf8_lossy(&name).into_owned());
                wifi.signal_percent = bus::get(&mut point, "Strength");
            }
        }
        if Some(&path) == primary.as_ref() {
            let config = bus::get::<OwnedObjectPath>(&mut connection, "Ip4Config");
            network.connection = Some(Connection {
                name: bus::get(&mut connection, "Id").unwrap_or_default(),
                kind: match kind.as_str() {
                    "802-11-wireless" => "wifi".into(),
                    "802-3-ethernet" => "ethernet".into(),
                    _ => kind,
                },
                address: match config {
                    Some(config) => address(&bus, config.as_str()).await,
                    None => None,
                },
            });
        }
    }
    Ok(network)
}

async fn address(bus: &zbus::Connection, config: &str) -> Option<String> {
    let object = (NAME, config, "org.freedesktop.NetworkManager.IP4Config");
    let mut config = bus::properties(bus, object).await.ok()?;
    let addresses: Vec<bus::Properties> = bus::get(&mut config, "AddressData")?;
    bus::get(&mut addresses.into_iter().next()?, "address")
}

pub async fn set_wifi(system: &Bus, enabled: bool) -> Result<Json, Error> {
    let bus = system.system().await?;
    let object = (ROOT.0, ROOT.1, "org.freedesktop.DBus.Properties");
    let body = (ROOT.2, "WirelessEnabled", Variant::from(enabled));
    bus::call(&bus, object, "Set", &body).await?;
    Ok(json!({"wifi_enabled": enabled}))
}
