use std::{
    fmt,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sqlx::{
    Sqlite, SqlitePool, Transaction,
    migrate::MigrateError,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use uuid::Uuid;

use crate::{Conversation, ConversationWithMessages, Message, MessageRole, MessageStatus, Reply};

/// How long a write waits for another one, for example from a backup tool.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum StoreError {
    /// The conversation does not exist.
    NotFound,
    /// The ID is already used by something else.
    Conflict,
    Database(sqlx::Error),
    Migration(MigrateError),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "conversation not found"),
            Self::Conflict => write!(f, "ID already in use"),
            Self::Database(error) => write!(f, "database error: {error}"),
            Self::Migration(error) => write!(f, "database migration failed: {error}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(e) if e.is_unique_violation() => Self::Conflict,
            _ => Self::Database(error),
        }
    }
}

pub(crate) type Result<T> = std::result::Result<T, StoreError>;

/// Conversations and their messages. Clones share one connection pool.
#[derive(Clone)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    /// Opens the database, creating it or bringing its schema up to date.
    /// Only the current user can read it, whatever directory it is in.
    pub async fn open(path: &Path) -> Result<Self> {
        restrict_access(path).map_err(sqlx::Error::Io)?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(BUSY_TIMEOUT);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        sqlx::migrate!()
            .run(&pool)
            .await
            .map_err(StoreError::Migration)?;
        Ok(Self { pool })
    }

    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Finishes pending work and closes the database.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Takes the write lock up front. A transaction that starts by reading can
    /// otherwise fail when it comes to write.
    pub(crate) async fn write(&self) -> Result<Transaction<'static, Sqlite>> {
        Ok(self.pool.begin_with("BEGIN IMMEDIATE").await?)
    }

    /// Creates an empty conversation. Repeating a call returns the existing one,
    /// so clients can safely retry.
    pub async fn create(&self, id: Uuid, title: &str) -> Result<Conversation> {
        let now = now_ms();
        sqlx::query(
            "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id.to_string())
        .bind(title)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;
        self.conversation(id).await
    }

    /// Adds a complete conversation, keeping its times. Returns false, changing
    /// nothing, if the conversation already exists.
    pub async fn import(&self, imported: &ConversationWithMessages) -> Result<bool> {
        let ConversationWithMessages {
            conversation,
            messages,
        } = imported;
        let mut tx = self.write().await?;
        let inserted = sqlx::query(
            "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(conversation.id.to_string())
        .bind(&conversation.title)
        .bind(conversation.created_at)
        .bind(conversation.updated_at)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            return Ok(false);
        }
        for (position, message) in (0..).zip(messages) {
            insert_message(&mut tx, conversation.id, position, message).await?;
        }
        tx.commit().await?;
        Ok(true)
    }

    /// All conversations, most recently used first.
    pub async fn list(&self) -> Result<Vec<Conversation>> {
        Ok(sqlx::query_as(
            "SELECT id, title, created_at, updated_at FROM conversations
             ORDER BY updated_at DESC, id",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn conversation(&self, id: Uuid) -> Result<Conversation> {
        sqlx::query_as("SELECT id, title, created_at, updated_at FROM conversations WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or(StoreError::NotFound)
    }

    pub async fn get(&self, id: Uuid) -> Result<ConversationWithMessages> {
        let conversation = self.conversation(id).await?;
        let messages = sqlx::query_as(
            "SELECT id, role, created_at, content, thinking, thinking_ms, status, error, cut_off,
                    output_tokens, tokens_per_second
             FROM messages WHERE conversation_id = ? ORDER BY position",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(ConversationWithMessages {
            conversation,
            messages,
        })
    }

    pub async fn rename(&self, id: Uuid, title: &str) -> Result<Conversation> {
        sqlx::query_as(
            "UPDATE conversations SET title = ? WHERE id = ?
             RETURNING id, title, created_at, updated_at",
        )
        .bind(title)
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StoreError::NotFound)
    }

    /// Deletes a conversation and its messages.
    pub async fn delete(&self, id: Uuid) -> Result<()> {
        let deleted = sqlx::query("DELETE FROM conversations WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        match deleted.rows_affected() {
            0 => Err(StoreError::NotFound),
            _ => Ok(()),
        }
    }

    /// Saves a user message and an empty reply to be filled in. If the message
    /// is already the latest one from the user, its old reply is replaced
    /// instead, which makes both retrying and resending safe.
    ///
    /// Returns up to `limit` messages ending with the user's, oldest first.
    pub async fn begin_reply(
        &self,
        conversation_id: Uuid,
        message_id: Uuid,
        content: &str,
        reply_id: Uuid,
        limit: u32,
    ) -> Result<Vec<(MessageRole, String)>> {
        let now = now_ms();
        let conversation = conversation_id.to_string();
        let mut tx = self.write().await?;

        let updated = sqlx::query("UPDATE conversations SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(&conversation)
            .execute(&mut *tx)
            .await?;
        if updated.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }

        let latest: Option<(String, i64)> = sqlx::query_as(
            "SELECT id, position FROM messages WHERE conversation_id = ? AND role = 'user'
             ORDER BY position DESC LIMIT 1",
        )
        .bind(&conversation)
        .fetch_optional(&mut *tx)
        .await?;

        let position = match latest {
            Some((id, position)) if id == message_id.to_string() => {
                sqlx::query("DELETE FROM messages WHERE conversation_id = ? AND position > ?")
                    .bind(&conversation)
                    .bind(position)
                    .execute(&mut *tx)
                    .await?;
                position
            }
            _ => {
                let position: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(MAX(position) + 1, 0) FROM messages WHERE conversation_id = ?",
                )
                .bind(&conversation)
                .fetch_one(&mut *tx)
                .await?;
                let message = Message {
                    id: message_id,
                    role: MessageRole::User,
                    created_at: now,
                    body: Reply {
                        content: content.to_owned(),
                        status: MessageStatus::Done,
                        ..Reply::default()
                    },
                };
                insert_message(&mut tx, conversation_id, position, &message).await?;
                position
            }
        };

        let reply = Message {
            id: reply_id,
            role: MessageRole::Assistant,
            created_at: now,
            body: Reply::default(),
        };
        insert_message(&mut tx, conversation_id, position + 1, &reply).await?;

        let mut history: Vec<(MessageRole, String)> = sqlx::query_as(
            "SELECT role, content FROM messages WHERE conversation_id = ? AND position <= ?
             ORDER BY position DESC LIMIT ?",
        )
        .bind(&conversation)
        .bind(position)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        history.reverse();
        Ok(history)
    }

    /// Stores the current state of a reply. Returns false if it no longer
    /// exists, because the conversation was deleted meanwhile.
    pub async fn save_reply(&self, id: Uuid, reply: &Reply) -> Result<bool> {
        let saved = sqlx::query(
            "UPDATE messages SET content = ?, thinking = ?, thinking_ms = ?, status = ?, error = ?,
                    cut_off = ?, output_tokens = ?, tokens_per_second = ?
             WHERE id = ?",
        )
        .bind(&reply.content)
        .bind(&reply.thinking)
        .bind(reply.thinking_ms)
        .bind(reply.status)
        .bind(&reply.error)
        .bind(reply.cut_off)
        .bind(reply.output_tokens)
        .bind(reply.tokens_per_second)
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(saved.rows_affected() > 0)
    }
}

/// SQLite gives the files it adds beside the database the same permissions, so
/// this has to happen first. On Windows, the user's data directory is private.
#[cfg(unix)]
fn restrict_access(path: &Path) -> std::io::Result<()> {
    use std::{
        fs::{self, OpenOptions, Permissions},
        io::ErrorKind,
        os::unix::fs::{OpenOptionsExt, PermissionsExt},
    };

    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    // Files left by an earlier version, or by a crash, may be more open.
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        match fs::set_permissions(&file, Permissions::from_mode(0o600)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn restrict_access(_: &Path) -> std::io::Result<()> {
    Ok(())
}

async fn insert_message(
    tx: &mut Transaction<'static, Sqlite>,
    conversation_id: Uuid,
    position: i64,
    message: &Message,
) -> Result<()> {
    let body = &message.body;
    sqlx::query(
        "INSERT INTO messages (id, conversation_id, position, role, created_at, content, thinking,
                thinking_ms, status, error, cut_off, output_tokens, tokens_per_second)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(message.id.to_string())
    .bind(conversation_id.to_string())
    .bind(position)
    .bind(message.role)
    .bind(message.created_at)
    .bind(&body.content)
    .bind(&body.thinking)
    .bind(body.thinking_ms)
    .bind(body.status)
    .bind(&body.error)
    .bind(body.cut_off)
    .bind(body.output_tokens)
    .bind(body.tokens_per_second)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The current time in Unix milliseconds.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}
