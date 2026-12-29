use std::{path::Path, sync::Mutex};

use futures_util::FutureExt;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::{platform::Reply, *};
use jarvis_memory::{Store, ToolStatus};

/// Pretends to be a computer, and records what it is told to do.
#[derive(Default)]
struct Fake {
    acts: Mutex<Vec<Action>>,
    trashed: Mutex<Vec<std::path::PathBuf>>,
    window_gone: Mutex<bool>,
    window_replaced: Mutex<bool>,
    hang: bool,
}

fn window(address: &str, app: &str, title: &str, pid: i32) -> Window {
    Window {
        address: address.into(),
        app: app.into(),
        title: title.into(),
        pid,
        ..Window::default()
    }
}

impl Platform for Fake {
    fn hardware(&self) -> Reply<'_, Hardware> {
        let hang = self.hang;
        async move {
            if hang {
                std::future::pending::<()>().await;
            }
            Ok(Hardware::default())
        }
        .boxed()
    }
    fn apps(&self) -> Reply<'_, Vec<App>> {
        let app = |id: &str, windows: &[&str]| App {
            id: id.into(),
            name: id.to_uppercase(),
            windows: windows.iter().map(|w| w.to_string()).collect(),
            ..App::default()
        };
        async move { Ok(vec![app("browser", &["0x1"]), app("idle", &[])]) }.boxed()
    }
    fn desktop(&self) -> Reply<'_, Desktop> {
        let mut windows = vec![
            window("0x1", "browser", "My secret mail", 7),
            window("0x2", "webapp", "Music", 7),
        ];
        if *self.window_gone.lock().unwrap() {
            windows.clear();
        }
        if *self.window_replaced.lock().unwrap() {
            windows[0] = window("0x1", "editor", "Unsaved work", 8);
        }
        async move {
            Ok(Desktop {
                windows,
                ..Desktop::default()
            })
        }
        .boxed()
    }
    fn services(&self) -> Reply<'_, Vec<Service>> {
        let service = |name: &str| Service {
            name: name.into(),
            state: "active".into(),
            ..Service::default()
        };
        async move {
            Ok(vec![
                service("sync.service"),
                service("dbus-broker.service"),
            ])
        }
        .boxed()
    }
    fn act<'a>(&'a self, action: &'a Action) -> Reply<'a, Value> {
        self.acts.lock().unwrap().push(action.clone());
        async { Ok(json!({"ok": true})) }.boxed()
    }
    fn trash<'a>(&'a self, path: &'a Path) -> Reply<'a, ()> {
        self.trashed.lock().unwrap().push(path.to_owned());
        async { Ok(()) }.boxed()
    }
}

struct Setup {
    tools: Tools,
    fake: Arc<Fake>,
    store: Store,
    dir: TempDir,
}

async fn setup_with(fake: Fake, access: Access) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    let store = Store::open(&dir.path().join("test.db")).await.unwrap();
    let fake = Arc::new(fake);
    let files = Files::new([dir.path().join("docs")]);
    let tools = Tools::new(fake.clone(), files, store.clone(), access);
    Setup {
        tools,
        fake,
        store,
        dir,
    }
}

async fn setup() -> Setup {
    setup_with(Fake::default(), Access::Full).await
}

impl Setup {
    async fn ask(&self, origin: Origin, name: &str, arguments: Value) -> Requested {
        let caller = Caller {
            origin,
            device: None,
            message: None,
        };
        let requested = self.tools.request(name, &arguments, caller).await;
        requested.unwrap()
    }

    fn acts(&self) -> usize {
        self.fake.acts.lock().unwrap().len()
    }

    async fn logged(&self) -> Vec<ToolStatus> {
        let runs = self.store.tool_runs(100).await.unwrap();
        runs.into_iter().map(|run| run.status).collect()
    }
}

#[tokio::test]
async fn harmless_actions_run_at_once_and_are_logged() {
    let s = setup().await;
    let volume = json!({"device": "output", "percent": 30});
    let done = s.ask(Origin::Model, "set_volume", volume).await;
    assert!(done.waiter.is_none());
    assert_eq!(done.view.run.status, ToolStatus::Done);
    assert_eq!(done.view.result, Some(json!({"ok": true})));
    assert_eq!(done.view.run.summary, "Set the speaker volume to 30%");
    assert_eq!(s.acts(), 1);
    assert_eq!(s.logged().await, [ToolStatus::Done]);
}

#[tokio::test]
async fn nothing_destructive_happens_before_approval() {
    let s = setup().await;
    let close = json!({"address": "0x1"});
    let asked = s.ask(Origin::Model, "close_window", close.clone()).await;
    let id = asked.view.run.id;
    assert_eq!(asked.view.run.status, ToolStatus::Pending);
    assert_eq!(asked.view.detail.unwrap(), "My secret mail (browser)");
    assert_eq!(s.acts(), 0);

    let (waited, decided) = tokio::join!(
        asked.waiter.unwrap().wait(),
        s.tools.decide(id, true, Some(id))
    );
    assert_eq!(waited.unwrap().run.status, ToolStatus::Done);
    assert_eq!(decided.unwrap().run.decided_by, Some(id));
    assert_eq!(s.acts(), 1);
    // An approval is good for one run only.
    assert!(s.tools.decide(id, true, None).await.is_err());
    assert_eq!(s.acts(), 1);

    // Pressing a button in the app is not an approval either.
    let asked = s.ask(Origin::User, "close_window", close).await;
    assert_eq!(asked.view.run.status, ToolStatus::Pending);
    let denied = s.tools.decide(asked.view.run.id, false, None).await;
    assert_eq!(denied.unwrap().run.status, ToolStatus::Denied);
    assert_eq!(s.acts(), 1);

    let log = format!("{:?}", s.store.tool_runs(10).await.unwrap());
    assert!(!log.contains("secret"), "titles stay out of the log");
}

#[tokio::test]
async fn approval_does_not_carry_over_to_something_else() {
    let s = setup().await;
    let asked = s
        .ask(Origin::User, "close_window", json!({"address": "0x1"}))
        .await;
    // Hyprland gives a new window the address of one that was closed.
    *s.fake.window_replaced.lock().unwrap() = true;
    let run = s.tools.decide(asked.view.run.id, true, None).await.unwrap();
    assert_eq!(run.run.status, ToolStatus::Failed);

    *s.fake.window_replaced.lock().unwrap() = false;
    let asked = s
        .ask(Origin::User, "close_window", json!({"address": "0x1"}))
        .await;
    *s.fake.window_gone.lock().unwrap() = true;
    let run = s.tools.decide(asked.view.run.id, true, None).await.unwrap();
    assert_eq!(run.run.status, ToolStatus::Failed);
    assert_eq!(s.acts(), 0);
}

#[tokio::test]
async fn stopping_a_reply_withdraws_its_request() {
    let s = setup().await;
    let quit = json!({"app_id": "browser"});
    let asked = s.ask(Origin::Model, "quit_app", quit).await;
    drop(asked.waiter);
    let decision = s.tools.decide(asked.view.run.id, true, None).await;
    assert!(matches!(decision, Err(Error::NotFound(_))));
    while s.logged().await != [ToolStatus::Cancelled] {
        tokio::task::yield_now().await;
    }
    assert_eq!(s.acts(), 0);
}

#[tokio::test]
async fn requests_expire_and_cannot_pile_up() {
    let s = setup().await;
    let quit = json!({"app_id": "browser"});
    let mut asked = Vec::new();
    for _ in 0..8 {
        asked.push(s.ask(Origin::Model, "quit_app", quit.clone()).await);
    }
    let caller = Caller {
        origin: Origin::Model,
        device: None,
        message: None,
    };
    let more = s.tools.request("quit_app", &quit, caller).await;
    assert!(matches!(more, Err(Error::Blocked(_))));

    tokio::time::pause();
    let waiter = asked.remove(0).waiter.unwrap();
    let expired = waiter.wait().await.unwrap();
    assert_eq!(expired.run.status, ToolStatus::Expired);
    assert_eq!(s.acts(), 0);
}

#[tokio::test]
async fn forcing_an_app_to_quit_names_everything_it_would_end() {
    let s = setup().await;
    let detail = async |force: bool| {
        let quit = json!({"app_id": "browser", "force": force});
        let asked = s.ask(Origin::User, "quit_app", quit).await;
        asked.view.detail.unwrap()
    };
    assert_eq!(detail(false).await, "My secret mail (browser)");
    let forced = detail(true).await;
    assert!(forced.contains("Music (webapp)"), "same process: {forced}");
}

#[tokio::test]
async fn refuses_what_does_not_exist_or_is_protected() {
    let s = setup().await;
    for (name, arguments) in [
        ("focus_window", json!({"address": "0x9"})),
        ("launch_app", json!({"app_id": "nope"})),
        ("quit_app", json!({"app_id": "idle"})),
        (
            "control_service",
            json!({"service": "dbus-broker.service", "action": "stop"}),
        ),
        (
            "control_service",
            json!({"service": "nope.service", "action": "start"}),
        ),
        ("trash_file", json!({"path": "/etc/passwd"})),
    ] {
        let refused = s.ask(Origin::Model, name, arguments).await;
        assert_eq!(refused.view.run.status, ToolStatus::Failed, "{name}");
        assert!(refused.waiter.is_none());
    }
    assert_eq!(s.acts(), 0);
    assert_eq!(s.logged().await.len(), 6, "refusals are logged too");
}

#[tokio::test]
async fn file_actions_need_approval_from_a_model() {
    let s = setup().await;
    let file = s.dir.path().canonicalize().unwrap().join("docs/a.txt");
    std::fs::write(&file, "a").unwrap();
    let trash = json!({"path": file});
    let asked = s.ask(Origin::Model, "trash_file", trash).await;
    assert!(s.fake.trashed.lock().unwrap().is_empty());
    let run = s.tools.decide(asked.view.run.id, true, None).await.unwrap();
    assert_eq!(run.run.status, ToolStatus::Done);
    assert_eq!(*s.fake.trashed.lock().unwrap(), vec![file.clone()]);

    let folder = file.with_file_name("new");
    let create = json!({"path": folder});
    let asked = s.ask(Origin::Model, "create_folder", create).await;
    assert!(!folder.exists());
    s.tools.decide(asked.view.run.id, true, None).await.unwrap();
    assert!(folder.is_dir());
}

#[tokio::test]
async fn access_can_be_limited() {
    let s = setup_with(Fake::default(), Access::ReadOnly).await;
    assert!(s.tools.specs().iter().all(|t| t.name != "launch_app"));
    let refused = s
        .ask(Origin::User, "launch_app", json!({"app_id": "browser"}))
        .await;
    assert_eq!(refused.view.run.status, ToolStatus::Failed);
    let allowed = s.ask(Origin::Model, "system_status", json!({})).await;
    assert_eq!(allowed.view.run.status, ToolStatus::Done);

    let s = setup_with(Fake::default(), Access::Off).await;
    assert!(s.tools.specs().is_empty());
    assert!(s.tools.inspect(Section::Hardware).await.is_err());
    assert_eq!(s.acts(), 0);
}

#[tokio::test]
async fn what_hangs_is_given_up_on() {
    let fake = Fake {
        hang: true,
        ..Fake::default()
    };
    let s = setup_with(fake, Access::Full).await;
    tokio::time::pause();
    let run = s.tools.inspect(Section::Hardware).await;
    assert_eq!(run, Err(Error::TimedOut));
}

#[tokio::test]
async fn systems_without_an_adapter_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("test.db")).await.unwrap();
    let tools = Tools::new(Arc::new(Unsupported), Files::new([]), store, Access::Full);
    let error = tools.inspect(Section::Audio).await.unwrap_err();
    assert!(matches!(error, Error::Unavailable(_)));
}
