use tempfile::TempDir;
use uuid::Uuid;

use crate::*;

/// The directory is deleted on drop, so tests must hold on to it.
async fn store() -> (TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("test.db")).await.unwrap();
    (dir, store)
}

fn done(content: &str) -> Reply {
    Reply {
        content: content.into(),
        status: MessageStatus::Done,
        ..Reply::default()
    }
}

/// Sends a message and stores a finished reply to it.
async fn exchange(store: &Store, conversation: Uuid, text: &str) -> (Uuid, Uuid) {
    let (message, reply) = (Uuid::new_v4(), Uuid::new_v4());
    store
        .begin_reply(conversation, message, text, reply, 100)
        .await
        .unwrap();
    let saved = store.save_reply(reply, &done(&format!("re: {text}"))).await;
    assert!(saved.unwrap());
    (message, reply)
}

async fn contents(store: &Store, id: Uuid) -> Vec<String> {
    let messages = store.get(id).await.unwrap().messages;
    messages.into_iter().map(|m| m.body.content).collect()
}

#[tokio::test]
async fn everything_survives_reopening() {
    let (dir, store) = store().await;
    let id = Uuid::new_v4();
    store.create(id, "Chat").await.unwrap();
    let (message, reply) = (Uuid::new_v4(), Uuid::new_v4());
    store
        .begin_reply(id, message, "hé 🙂'; DROP TABLE messages;--", reply, 100)
        .await
        .unwrap();
    let body = Reply {
        content: "answer".into(),
        thinking: Some("hm".into()),
        thinking_ms: Some(1200),
        status: MessageStatus::Done,
        error: None,
        cut_off: true,
        output_tokens: Some(42),
        tokens_per_second: Some(81.5),
    };
    store.save_reply(reply, &body).await.unwrap();
    let before = store.get(id).await.unwrap();
    store.close().await;

    let store = Store::open(&dir.path().join("test.db")).await.unwrap();
    let after = store.get(id).await.unwrap();
    assert_eq!(after, before);
    assert_eq!(after.messages[0].id, message);
    assert_eq!(after.messages[0].role, MessageRole::User);
    assert_eq!(
        after.messages[0].body.content,
        "hé 🙂'; DROP TABLE messages;--"
    );
    assert_eq!(after.messages[1].id, reply);
    assert_eq!(after.messages[1].role, MessageRole::Assistant);
    assert_eq!(after.messages[1].body, body);
    assert!(after.messages[0].created_at > 1_700_000_000_000);
}

#[tokio::test]
async fn keeps_order_and_separates_conversations() {
    let (_dir, store) = store().await;
    let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
    store.create(a, "A").await.unwrap();
    store.create(b, "B").await.unwrap();
    // Fast enough that timestamps tie, so only positions can give the order.
    for i in 0..10 {
        exchange(&store, a, &format!("a{i}")).await;
        exchange(&store, b, &format!("b{i}")).await;
    }
    let expected = |name: &str| -> Vec<String> {
        (0..10)
            .flat_map(|i| [format!("{name}{i}"), format!("re: {name}{i}")])
            .collect()
    };
    assert_eq!(contents(&store, a).await, expected("a"));
    assert_eq!(contents(&store, b).await, expected("b"));
}

#[tokio::test]
async fn lists_recent_first_and_renaming_does_not_reorder() {
    let (_dir, store) = store().await;
    let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
    store.create(a, "A").await.unwrap();
    store.create(b, "B").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    exchange(&store, a, "hi").await;

    let renamed = store.rename(b, "New name").await.unwrap();
    assert_eq!(renamed.title, "New name");
    let titles: Vec<_> = store.list().await.unwrap();
    let titles: Vec<_> = titles.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["A", "New name"]);
}

#[tokio::test]
async fn delete_removes_only_that_conversation_and_its_messages() {
    let (_dir, store) = store().await;
    let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
    store.create(a, "A").await.unwrap();
    store.create(b, "B").await.unwrap();
    let (_, orphan) = exchange(&store, a, "a").await;
    exchange(&store, b, "b").await;

    store.delete(a).await.unwrap();
    assert!(matches!(store.get(a).await, Err(StoreError::NotFound)));
    assert!(matches!(store.delete(a).await, Err(StoreError::NotFound)));
    assert!(matches!(
        store.rename(a, "x").await,
        Err(StoreError::NotFound)
    ));
    assert!(!store.save_reply(orphan, &done("late")).await.unwrap());
    assert_eq!(contents(&store, b).await, ["b", "re: b"]);
}

#[tokio::test]
async fn resending_a_message_replaces_the_reply() {
    let (_dir, store) = store().await;
    let id = Uuid::new_v4();
    store.create(id, "A").await.unwrap();
    let (first, _) = exchange(&store, id, "one").await;
    let (second, _) = exchange(&store, id, "two").await;

    let reply = Uuid::new_v4();
    let history = store
        .begin_reply(id, second, "two", reply, 100)
        .await
        .unwrap();
    assert_eq!(
        history,
        [
            (MessageRole::User, "one".into()),
            (MessageRole::Assistant, "re: one".into()),
            (MessageRole::User, "two".into()),
        ]
    );
    store.save_reply(reply, &done("again")).await.unwrap();
    assert_eq!(
        contents(&store, id).await,
        ["one", "re: one", "two", "again"]
    );

    // Only the latest message can be resent, and a refusal changes nothing.
    let stale = store
        .begin_reply(id, first, "one", Uuid::new_v4(), 100)
        .await;
    assert!(matches!(stale, Err(StoreError::Conflict)));
    assert_eq!(
        contents(&store, id).await,
        ["one", "re: one", "two", "again"]
    );
}

#[tokio::test]
async fn history_is_limited_to_the_newest() {
    let (_dir, store) = store().await;
    let id = Uuid::new_v4();
    store.create(id, "A").await.unwrap();
    exchange(&store, id, "one").await;
    let history = store
        .begin_reply(id, Uuid::new_v4(), "two", Uuid::new_v4(), 2)
        .await
        .unwrap();
    assert_eq!(
        history,
        [
            (MessageRole::Assistant, "re: one".into()),
            (MessageRole::User, "two".into()),
        ]
    );
}

#[tokio::test]
async fn create_and_import_can_be_repeated() {
    let (_dir, store) = store().await;
    let id = Uuid::new_v4();
    let first = store.create(id, "First").await.unwrap();
    assert_eq!(store.create(id, "Second").await.unwrap(), first);

    let imported = ConversationWithMessages {
        conversation: Conversation {
            id: Uuid::new_v4(),
            title: "Old".into(),
            created_at: 5,
            updated_at: 7,
        },
        messages: ["x", "y"]
            .map(|text| Message {
                id: Uuid::new_v4(),
                role: MessageRole::User,
                created_at: 7,
                body: done(text),
            })
            .into(),
    };
    assert!(store.import(&imported).await.unwrap());
    assert!(!store.import(&imported).await.unwrap());
    let stored = store.get(imported.conversation.id).await.unwrap();
    assert_eq!(stored, imported);

    // A clash partway through leaves nothing behind.
    let mut clash = imported.clone();
    clash.conversation.id = Uuid::new_v4();
    assert!(matches!(
        store.import(&clash).await,
        Err(StoreError::Conflict)
    ));
    assert_eq!(store.list().await.unwrap().len(), 2);
}

#[tokio::test]
async fn concurrent_writes_all_land() {
    let (_dir, store) = store().await;
    let id = Uuid::new_v4();
    store.create(id, "A").await.unwrap();
    let tasks: Vec<_> = (0..20)
        .map(|i| {
            let store = store.clone();
            tokio::spawn(async move { exchange(&store, id, &i.to_string()).await })
        })
        .collect();
    for task in tasks {
        task.await.unwrap();
    }
    let messages = store.get(id).await.unwrap().messages;
    assert_eq!(messages.len(), 40);
    for pair in messages.chunks(2) {
        assert_eq!(
            pair[1].body.content,
            format!("re: {}", pair[0].body.content)
        );
    }
}

#[tokio::test]
async fn a_damaged_database_is_reported_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.db");
    let garbage = b"this is not a database".repeat(100);
    std::fs::write(&path, &garbage).unwrap();
    assert!(Store::open(&path).await.is_err());
    assert_eq!(std::fs::read(&path).unwrap(), garbage);
}

const NOW: i64 = 1_800_000_000_000;

async fn paired(store: &Store, token: &str, now: i64) -> Device {
    store.set_pairing_code("code", now).await.unwrap();
    let device = store.pair("code", "Phone", token, now).await.unwrap();
    device.unwrap()
}

#[tokio::test]
async fn a_pairing_code_works_once_and_not_for_long() {
    let (_dir, store) = store().await;
    let pair = |code: &'static str, token: &'static str, now| {
        let store = store.clone();
        async move { store.pair(code, "x", token, now).await.unwrap().is_some() }
    };
    assert!(!pair("code", "a", NOW).await, "no code was issued");
    store.set_pairing_code("code", NOW).await.unwrap();
    assert!(pair("code", "a", NOW).await);
    assert!(!pair("code", "b", NOW).await, "already used");

    store.set_pairing_code("code", NOW).await.unwrap();
    assert!(!pair("code", "b", NOW + PAIRING_CODE_LIFETIME).await);

    store.set_pairing_code("old", NOW).await.unwrap();
    store.set_pairing_code("new", NOW).await.unwrap();
    assert!(!pair("old", "b", NOW).await, "replaced");
    assert!(pair("new", "b", NOW).await);
}

#[tokio::test]
async fn guessing_disables_the_pairing_code() {
    let (_dir, store) = store().await;
    store.set_pairing_code("code", NOW).await.unwrap();
    for _ in 0..5 {
        assert!(store.pair("bad", "x", "t", NOW).await.unwrap().is_none());
    }
    assert!(store.pair("code", "x", "t", NOW).await.unwrap().is_none());
    store.set_pairing_code("code", NOW).await.unwrap();
    assert!(store.pair("code", "x", "t", NOW).await.unwrap().is_some());
}

#[tokio::test]
async fn one_code_pairs_one_device_even_in_a_race() {
    let (_dir, store) = store().await;
    store.set_pairing_code("code", NOW).await.unwrap();
    let tasks: Vec<_> = (0..4)
        .map(|i| {
            let store = store.clone();
            tokio::spawn(async move { store.pair("code", "x", &i.to_string(), NOW).await })
        })
        .collect();
    let mut paired = 0;
    for task in tasks {
        paired += i32::from(task.await.unwrap().unwrap().is_some());
    }
    assert_eq!(paired, 1);
}

#[tokio::test]
async fn access_ends_when_unused_and_eventually_anyway() {
    let (_dir, store) = store().await;
    paired(&store, "idle", NOW).await;
    paired(&store, "busy", NOW).await;
    let valid = |token: &'static str, now| {
        let store = store.clone();
        async move { store.authenticate(token, now).await.unwrap().is_some() }
    };
    assert!(!valid("unknown", NOW).await);
    let mut now = NOW;
    while now < NOW + DEVICE_LIFETIME {
        assert!(valid("busy", now).await);
        now += DEVICE_IDLE_LIFETIME - 1;
    }
    assert!(!valid("busy", NOW + DEVICE_LIFETIME).await);
    assert!(valid("idle", NOW + DEVICE_IDLE_LIFETIME - 1).await);

    paired(&store, "idle2", NOW).await;
    assert!(!valid("idle2", NOW + DEVICE_IDLE_LIFETIME).await);
}

#[tokio::test]
async fn revoking_is_immediate_and_specific() {
    let (dir, store) = store().await;
    let a = paired(&store, "a", NOW).await;
    let b = paired(&store, "b", NOW).await;
    // Another process, as the command line is.
    let other = Store::open(&dir.path().join("test.db")).await.unwrap();
    assert!(other.revoke(a.id).await.unwrap());
    assert!(!other.revoke(a.id).await.unwrap());
    assert!(store.authenticate("a", NOW).await.unwrap().is_none());
    assert_eq!(store.authenticate("b", NOW).await.unwrap(), Some(b.clone()));
    assert_eq!(store.devices(NOW).await.unwrap(), [b]);

    store.set_pairing_code("code", NOW).await.unwrap();
    assert_eq!(other.revoke_all().await.unwrap(), 1);
    assert!(store.authenticate("b", NOW).await.unwrap().is_none());
    assert!(store.pair("code", "x", "c", NOW).await.unwrap().is_none());
}

/// Databases made before devices existed must keep their conversations.
#[tokio::test]
async fn upgrades_a_database_from_the_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let old = Store::open(&path).await.unwrap();
    let id = Uuid::new_v4();
    old.create(id, "Kept").await.unwrap();
    for sql in [
        "DROP TABLE devices",
        "DROP TABLE pairing_code",
        "DELETE FROM _sqlx_migrations WHERE version = 2",
    ] {
        sqlx::query(sql).execute(old.pool()).await.unwrap();
    }
    old.close().await;

    let store = Store::open(&path).await.unwrap();
    assert_eq!(store.get(id).await.unwrap().conversation.title, "Kept");
    paired(&store, "t", NOW).await;
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_user_can_read_the_database() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    // As an earlier version left it.
    fs::write(&path, "").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let store = Store::open(&path).await.unwrap();
    store.create(Uuid::new_v4(), "A").await.unwrap();
    let files: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(files.len(), 3, "the database, its log and its index");
    for file in files {
        let mode = file.unwrap().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[tokio::test]
async fn the_audit_log_outlives_chats_and_restarts() {
    let (_dir, store) = store().await;
    let chat = store.create(Uuid::new_v4(), "Chat").await.unwrap().id;
    let (_, reply) = exchange(&store, chat, "hi").await;
    let run = |summary: &str, status, message_id, created_at| ToolRun {
        id: Uuid::new_v4(),
        tool: "notify".into(),
        summary: summary.into(),
        risk: ToolRisk::ReadOnly,
        origin: ToolOrigin::Model,
        requested_by: Some(Uuid::new_v4()),
        decided_by: None,
        message_id,
        status,
        error: None,
        created_at,
        finished_at: None,
    };
    let now = now_ms();
    let mut first = run("first", ToolStatus::Pending, Some(reply), now);
    let second = run("second", ToolStatus::Running, None, now);
    let ancient = run("ancient", ToolStatus::Done, None, 0);
    for run in [&first, &second, &ancient] {
        store.add_tool_run(run).await.unwrap();
    }
    first.status = ToolStatus::Done;
    first.decided_by = Some(Uuid::new_v4());
    store.update_tool_run(&first).await.unwrap();
    assert_eq!(store.tool_runs_in(chat).await.unwrap(), [first.clone()]);

    store.delete(chat).await.unwrap();
    store.tidy_tool_runs(now).await.unwrap();
    let kept = store.tool_runs(10).await.unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].summary, "second");
    assert_eq!(kept[0].status, ToolStatus::Cancelled);
    assert_eq!(kept[1], first);
    assert_eq!(store.tool_runs(1).await.unwrap().len(), 1);
}
