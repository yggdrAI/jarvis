//! D-Bus, connected to when first needed.

use std::collections::HashMap;

use serde_json::{Value as Json, json};
use tokio::sync::Mutex;
use zbus::{Connection, Message, OwnedVariant, Variant};

use crate::Error;

#[derive(Default)]
pub struct Bus(Mutex<Option<Connection>>);

/// Where to find an object: bus name, path and interface.
pub type Object<'a> = (&'a str, &'a str, &'a str);

pub type Properties = HashMap<String, OwnedVariant>;

impl Bus {
    pub async fn system(&self) -> Result<Connection, Error> {
        self.connect(Connection::system()).await
    }

    pub async fn session(&self) -> Result<Connection, Error> {
        self.connect(Connection::session()).await
    }

    async fn connect(
        &self,
        new: impl Future<Output = zbus::Result<Connection>>,
    ) -> Result<Connection, Error> {
        let mut current = self.0.lock().await;
        if let Some(connection) = current.as_ref().filter(|c| !c.is_closed()) {
            return Ok(connection.clone());
        }
        let connection = new.await.map_err(|error| {
            eprintln!("[jarvis-agent] no D-Bus: {error}");
            Error::Unavailable("D-Bus is not running.".into())
        })?;
        Ok(current.insert(connection).clone())
    }
}

pub async fn call<B>(
    connection: &Connection,
    (name, path, interface): Object<'_>,
    method: &str,
    body: &B,
) -> Result<Message, Error>
where
    B: serde::Serialize + zbus::DynamicType,
{
    connection
        .call_method(Some(name), path, Some(interface), method, body)
        .await
        .map_err(|error| explain(name, error))
}

pub async fn properties(
    connection: &Connection,
    (name, path, interface): Object<'_>,
) -> Result<Properties, Error> {
    let object = (name, path, "org.freedesktop.DBus.Properties");
    let reply = call(connection, object, "GetAll", &interface).await?;
    reply
        .body()
        .deserialize()
        .map_err(|e| Error::Failed(format!("{name}: {e}")))
}

/// None if it is missing or of another type.
pub fn get<T: TryFrom<OwnedVariant>>(properties: &mut Properties, name: &str) -> Option<T> {
    properties.remove(name)?.try_into().ok()
}

fn explain(service: &str, error: zbus::Error) -> Error {
    let name = match &error {
        zbus::Error::MethodError(name, ..) => name.to_string(),
        zbus::Error::FDO(error) => zbus::DBusError::name(&**error).to_string(),
        _ => String::new(),
    };
    match name.rsplit('.').next().unwrap_or_default() {
        "ServiceUnknown" | "NameHasNoOwner" => {
            Error::Unavailable(format!("{service} is not running."))
        }
        "AccessDenied" | "InteractiveAuthorizationRequired" | "PermissionDenied" => {
            Error::Blocked("The system does not allow this.".into())
        }
        _ => Error::Failed(format!("{service}: {error}")),
    }
}

pub async fn notify(bus: &Bus, title: &str, body: &str) -> Result<Json, Error> {
    // The body may contain markup, and this text is not meant to.
    let body = body
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let actions: [&str; 0] = [];
    let hints: HashMap<&str, Variant<'_>> = HashMap::new();
    call(
        &bus.session().await?,
        (
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        ),
        "Notify",
        &(
            "JARVIS",
            0u32,
            "",
            title,
            body,
            actions.as_slice(),
            hints,
            -1i32,
        ),
    )
    .await?;
    Ok(json!({"shown": true}))
}
