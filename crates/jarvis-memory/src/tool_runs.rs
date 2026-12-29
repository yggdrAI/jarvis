//! The audit log of tools. Callers decide what a summary may contain.

use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::store::{Result, Store};

const RETENTION: i64 = 90 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum ToolRisk {
    ReadOnly,
    Reversible,
    /// May lose something, such as unsaved work.
    Destructive,
}

/// Who wanted a tool to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum ToolOrigin {
    /// The model decided to, while replying.
    Model,
    /// The user pressed a button.
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum ToolStatus {
    /// Waiting for the user to approve it.
    Pending,
    Running,
    Done,
    Failed,
    Denied,
    /// Nobody decided in time.
    Expired,
    /// Withdrawn, or cut off by JARVIS stopping.
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolRun {
    pub id: Uuid,
    pub tool: String,
    pub summary: String,
    pub risk: ToolRisk,
    pub origin: ToolOrigin,
    #[serde(skip)]
    pub requested_by: Option<Uuid>,
    #[serde(skip)]
    pub decided_by: Option<Uuid>,
    pub message_id: Option<Uuid>,
    pub status: ToolStatus,
    pub error: Option<String>,
    pub created_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(try_from = "String")]
    id: Uuid,
    tool: String,
    summary: String,
    risk: ToolRisk,
    origin: ToolOrigin,
    requested_by: Option<String>,
    decided_by: Option<String>,
    message_id: Option<String>,
    status: ToolStatus,
    error: Option<String>,
    created_at: i64,
    finished_at: Option<i64>,
}

impl From<Row> for ToolRun {
    fn from(row: Row) -> Self {
        let id = |text: Option<String>| text.and_then(|text| text.parse().ok());
        Self {
            id: row.id,
            tool: row.tool,
            summary: row.summary,
            risk: row.risk,
            origin: row.origin,
            requested_by: id(row.requested_by),
            decided_by: id(row.decided_by),
            message_id: id(row.message_id),
            status: row.status,
            error: row.error,
            created_at: row.created_at,
            finished_at: row.finished_at,
        }
    }
}

impl Store {
    pub async fn add_tool_run(&self, run: &ToolRun) -> Result<()> {
        sqlx::query(
            "INSERT INTO tool_runs (id, tool, summary, risk, origin, requested_by, decided_by,
                    message_id, status, error, created_at, finished_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(run.id.to_string())
        .bind(&run.tool)
        .bind(&run.summary)
        .bind(run.risk)
        .bind(run.origin)
        .bind(run.requested_by.map(|id| id.to_string()))
        .bind(run.decided_by.map(|id| id.to_string()))
        .bind(run.message_id.map(|id| id.to_string()))
        .bind(run.status)
        .bind(&run.error)
        .bind(run.created_at)
        .bind(run.finished_at)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Records how a run went on. What was asked for never changes.
    pub async fn update_tool_run(&self, run: &ToolRun) -> Result<()> {
        sqlx::query(
            "UPDATE tool_runs SET status = ?, error = ?, decided_by = ?, finished_at = ?
             WHERE id = ?",
        )
        .bind(run.status)
        .bind(&run.error)
        .bind(run.decided_by.map(|id| id.to_string()))
        .bind(run.finished_at)
        .bind(run.id.to_string())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// The most recent runs, newest first.
    pub async fn tool_runs(&self, limit: u32) -> Result<Vec<ToolRun>> {
        let rows: Vec<Row> =
            sqlx::query_as("SELECT * FROM tool_runs ORDER BY created_at DESC, rowid DESC LIMIT ?")
                .bind(limit)
                .fetch_all(self.pool())
                .await?;
        Ok(rows.into_iter().map(ToolRun::from).collect())
    }

    /// The runs that were part of a conversation's replies, oldest first.
    pub async fn tool_runs_in(&self, conversation_id: Uuid) -> Result<Vec<ToolRun>> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT tool_runs.* FROM messages JOIN tool_runs ON message_id = messages.id
             WHERE conversation_id = ? ORDER BY tool_runs.created_at, tool_runs.rowid",
        )
        .bind(conversation_id.to_string())
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().map(ToolRun::from).collect())
    }

    /// Call once at startup, when nothing can be running: marks what the last
    /// shutdown cut off, and drops entries that are too old to keep.
    pub async fn tidy_tool_runs(&self, now: i64) -> Result<()> {
        sqlx::query(
            "UPDATE tool_runs SET status = 'cancelled', finished_at = ?
             WHERE status IN ('pending', 'running')",
        )
        .bind(now)
        .execute(self.pool())
        .await?;
        sqlx::query("DELETE FROM tool_runs WHERE created_at < ?")
            .bind(now - RETENTION)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}
