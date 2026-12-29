//! Paired clients. Callers hash every secret first, so none reaches this crate.
//!
//! Functions that depend on the time take it as `now`, in Unix milliseconds.

use sqlx::FromRow;
use uuid::Uuid;

use crate::store::{Result, Store};

const MINUTE: i64 = 60 * 1000;
const DAY: i64 = 24 * 60 * MINUTE;

pub const PAIRING_CODE_LIFETIME: i64 = 5 * MINUTE;
/// Wrong guesses before a pairing code stops working.
const MAX_PAIRING_ATTEMPTS: i64 = 5;
/// A device must pair again this long after pairing, however much it is used.
pub const DEVICE_LIFETIME: i64 = 90 * DAY;
/// Or sooner, if it goes unused for this long.
pub const DEVICE_IDLE_LIFETIME: i64 = 14 * DAY;
/// Limits how often use is recorded, so that reading does not mean writing.
const USE_RESOLUTION: i64 = 60 * MINUTE;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Device {
    #[sqlx(try_from = "String")]
    pub id: Uuid,
    pub name: String,
    pub created_at: i64,
    pub last_used_at: i64,
    pub expires_at: i64,
}

impl Device {
    /// When access ends if the device is not used again.
    pub fn access_ends_at(&self) -> i64 {
        self.expires_at
            .min(self.last_used_at + DEVICE_IDLE_LIFETIME)
    }
}

impl Store {
    /// Makes this the only valid pairing code.
    pub async fn set_pairing_code(&self, code_hash: &str, now: i64) -> Result<()> {
        sqlx::query(
            "INSERT OR REPLACE INTO pairing_code (slot, code_hash, expires_at) VALUES (1, ?, ?)",
        )
        .bind(code_hash)
        .bind(now + PAIRING_CODE_LIFETIME)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Uses up the pairing code to add a device. None if the code is wrong,
    /// expired or already used.
    pub async fn pair(
        &self,
        code_hash: &str,
        name: &str,
        token_hash: &str,
        now: i64,
    ) -> Result<Option<Device>> {
        let mut tx = self.write().await?;
        let accepted = sqlx::query(
            "DELETE FROM pairing_code WHERE code_hash = ? AND expires_at > ? AND attempts < ?",
        )
        .bind(code_hash)
        .bind(now)
        .bind(MAX_PAIRING_ATTEMPTS)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;
        if !accepted {
            sqlx::query("UPDATE pairing_code SET attempts = attempts + 1 WHERE attempts < ?")
                .bind(MAX_PAIRING_ATTEMPTS)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(None);
        }

        let device = Device {
            id: Uuid::new_v4(),
            name: name.to_owned(),
            created_at: now,
            last_used_at: now,
            expires_at: now + DEVICE_LIFETIME,
        };
        sqlx::query(
            "INSERT INTO devices (id, name, token_hash, created_at, last_used_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(device.id.to_string())
        .bind(&device.name)
        .bind(token_hash)
        .bind(device.created_at)
        .bind(device.last_used_at)
        .bind(device.expires_at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(device))
    }

    /// The device a token belongs to, if it still has access.
    pub async fn authenticate(&self, token_hash: &str, now: i64) -> Result<Option<Device>> {
        let device: Option<Device> = sqlx::query_as(
            "SELECT id, name, created_at, last_used_at, expires_at FROM devices
             WHERE token_hash = ?",
        )
        .bind(token_hash)
        .fetch_optional(self.pool())
        .await?;
        let Some(device) = device.filter(|device| now < device.access_ends_at()) else {
            return Ok(None);
        };
        if now - device.last_used_at >= USE_RESOLUTION {
            sqlx::query("UPDATE devices SET last_used_at = ? WHERE id = ?")
                .bind(now)
                .bind(device.id.to_string())
                .execute(self.pool())
                .await?;
        }
        Ok(Some(device))
    }

    /// Devices that still have access, newest first. Forgets the others.
    pub async fn devices(&self, now: i64) -> Result<Vec<Device>> {
        sqlx::query("DELETE FROM devices WHERE MIN(expires_at, last_used_at + ?) <= ?")
            .bind(DEVICE_IDLE_LIFETIME)
            .bind(now)
            .execute(self.pool())
            .await?;
        Ok(sqlx::query_as(
            "SELECT id, name, created_at, last_used_at, expires_at FROM devices
             ORDER BY created_at DESC, id",
        )
        .fetch_all(self.pool())
        .await?)
    }

    /// Ends a device's access. Returns false if there is no such device.
    pub async fn revoke(&self, id: Uuid) -> Result<bool> {
        let revoked = sqlx::query("DELETE FROM devices WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(revoked.rows_affected() > 0)
    }

    /// Ends all access, including a pairing code not yet used.
    pub async fn revoke_all(&self) -> Result<u64> {
        let mut tx = self.write().await?;
        sqlx::query("DELETE FROM pairing_code")
            .execute(&mut *tx)
            .await?;
        let revoked = sqlx::query("DELETE FROM devices").execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(revoked.rows_affected())
    }
}
