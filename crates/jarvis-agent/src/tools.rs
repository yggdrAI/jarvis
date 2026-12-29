//! Request → validation → authorization → approval → execution → result.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use jarvis_core::ToolSpec;
use jarvis_memory::{Store, StoreError, ToolRun, ToolStatus, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    sync::{Semaphore, oneshot},
    time,
};
use uuid::Uuid;

use crate::{
    Action, Call, Error, FileAction, Files, Origin, Platform, Query, ServiceAction, Window,
    call::specs,
};

/// How long a request waits for the user.
const APPROVAL_TIME: Duration = Duration::from_secs(120);
const EXECUTION_TIME: Duration = Duration::from_secs(15);
const MAX_PENDING: usize = 8;
const MAX_RUNNING: usize = 4;
/// How many apps or services a model gets to see at once.
const MAX_LISTED: usize = 15;
/// Stopping these takes the desktop session, or JARVIS itself, with them.
const PROTECTED_SERVICES: [&str; 4] = ["dbus", "systemd-", "wayland-", "jarvis"];

/// What JARVIS may do on this computer at all, whoever asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    Off,
    ReadOnly,
    Full,
}

pub struct Caller {
    pub origin: Origin,
    /// The paired device behind the request.
    pub device: Option<Uuid>,
    /// The reply that the request is part of.
    pub message: Option<Uuid>,
}

/// A run, with what is not kept in the audit log.
#[derive(Debug, Clone, Serialize)]
pub struct RunView {
    #[serde(flatten)]
    pub run: ToolRun,
    /// What exactly would be affected. Only while waiting for approval.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
}

impl From<ToolRun> for RunView {
    fn from(run: ToolRun) -> Self {
        Self {
            run,
            detail: None,
            result: None,
        }
    }
}

pub struct Requested {
    pub view: RunView,
    /// Present when a model has to wait for the user's decision.
    pub waiter: Option<Waiter>,
}

/// Withdraws the request when dropped, so that nothing can be approved for a
/// reply that was stopped.
pub struct Waiter {
    tools: Tools,
    id: Uuid,
    decided: oneshot::Receiver<RunView>,
}

impl Waiter {
    /// None if JARVIS is shutting down.
    pub async fn wait(mut self) -> Option<RunView> {
        (&mut self.decided).await.ok()
    }
}

impl Drop for Waiter {
    fn drop(&mut self) {
        if let Some(pending) = self.tools.take(self.id)
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            let tools = self.tools.clone();
            runtime.spawn(async move { tools.close(pending, ToolStatus::Cancelled, None).await });
        }
    }
}

/// What a call would affect.
#[derive(Default)]
struct Affected {
    /// In words, for the user to decide.
    detail: Option<String>,
    /// Address, process and app of each window. Addresses alone are reused as
    /// soon as a window closes, and titles change by themselves.
    windows: Vec<(String, i32, String)>,
}

impl Affected {
    fn windows<'a>(windows: impl IntoIterator<Item = &'a Window>) -> Self {
        let windows: Vec<&Window> = windows.into_iter().collect();
        let labels: Vec<String> = windows
            .iter()
            .map(|window| format!("{} ({})", window.title, window.app))
            .collect();
        let mut ids: Vec<_> = windows
            .iter()
            .map(|window| (window.address.clone(), window.pid, window.app.clone()))
            .collect();
        ids.sort();
        Self {
            detail: Some(labels.join("\n")),
            windows: ids,
        }
    }
}

struct Pending {
    view: RunView,
    call: Call,
    windows: Vec<(String, i32, String)>,
    decided: oneshot::Sender<RunView>,
}

/// Parts of the system that can be watched. Looking is not audited.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Hardware,
    Apps,
    Desktop,
    Audio,
    Network,
    Services,
}

#[derive(Clone)]
pub struct Tools(Arc<Inner>);

struct Inner {
    platform: Arc<dyn Platform>,
    files: Arc<Files>,
    store: Store,
    access: Access,
    pending: Mutex<HashMap<Uuid, Pending>>,
    running: Semaphore,
}

impl Tools {
    pub fn new(platform: Arc<dyn Platform>, files: Files, store: Store, access: Access) -> Self {
        Self(Arc::new(Inner {
            platform,
            files: Arc::new(files),
            store,
            access,
            pending: Mutex::default(),
            running: Semaphore::new(MAX_RUNNING),
        }))
    }

    pub fn access(&self) -> Access {
        self.0.access
    }

    /// The tools to offer to a model.
    pub fn specs(&self) -> Vec<ToolSpec> {
        match self.0.access {
            Access::Off => Vec::new(),
            Access::ReadOnly => specs(true),
            Access::Full => specs(false),
        }
    }

    pub async fn inspect(&self, section: Section) -> Result<Value, Error> {
        if self.0.access == Access::Off {
            return Err(Error::Blocked("System access is turned off.".into()));
        }
        let platform = &self.0.platform;
        let read = async {
            match section {
                Section::Hardware => value(platform.hardware().await?),
                Section::Apps => value(platform.apps().await?),
                Section::Desktop => value(platform.desktop().await?),
                Section::Audio => value(platform.audio().await?),
                Section::Network => value(platform.network().await?),
                Section::Services => value(self.services().await?),
            }
        };
        limited(read).await
    }

    /// Runs a tool, or puts it up for approval. An error means that the request
    /// was not understood or not recorded, and nothing happened.
    pub async fn request(
        &self,
        name: &str,
        arguments: &Value,
        caller: Caller,
    ) -> Result<Requested, Error> {
        let call = Call::parse(name, arguments)?;
        let (tools, name) = (self.clone(), name.to_owned());
        // A task of its own, so that a client that goes away cannot leave a
        // run half recorded.
        detached(async move { tools.begin(name, call, caller).await }).await
    }

    async fn begin(&self, tool: String, call: Call, caller: Caller) -> Result<Requested, Error> {
        let mut view = RunView::from(ToolRun {
            id: Uuid::new_v4(),
            tool,
            summary: summary(&call),
            risk: call.risk(),
            origin: caller.origin,
            requested_by: caller.device,
            decided_by: None,
            message_id: caller.message,
            status: ToolStatus::Running,
            error: None,
            created_at: now_ms(),
            finished_at: None,
        });

        let checked = match self.authorize(&call) {
            Ok(()) => limited(self.examine(&call)).await,
            Err(error) => Err(error),
        };
        let windows = match checked {
            Ok(affected) => {
                view.detail = affected.detail;
                affected.windows
            }
            Err(error) => {
                finish(&mut view, Err(error));
                self.0.store.add_tool_run(&view.run).await.map_err(audit)?;
                return Ok(Requested { view, waiter: None });
            }
        };

        if !call.needs_approval(caller.origin) {
            self.0.store.add_tool_run(&view.run).await.map_err(audit)?;
            let view = self.run(view, &call).await;
            return Ok(Requested { view, waiter: None });
        }

        view.run.status = ToolStatus::Pending;
        if self.pending().len() >= MAX_PENDING {
            return Err(Error::Blocked(
                "Too many actions are already waiting for approval.".into(),
            ));
        }
        self.0.store.add_tool_run(&view.run).await.map_err(audit)?;
        let id = view.run.id;
        let (decided, receiver) = oneshot::channel();
        self.pending().insert(
            id,
            Pending {
                view: view.clone(),
                call,
                windows,
                decided,
            },
        );
        let tools = self.clone();
        tokio::spawn(async move {
            time::sleep(APPROVAL_TIME).await;
            if let Some(pending) = tools.take(id) {
                tools.close(pending, ToolStatus::Expired, None).await;
            }
        });
        let waiter = (caller.origin == Origin::Model).then(|| Waiter {
            tools: self.clone(),
            id,
            decided: receiver,
        });
        Ok(Requested { view, waiter })
    }

    /// Settles a waiting request. Each one can be decided once only.
    pub async fn decide(
        &self,
        id: Uuid,
        approve: bool,
        device: Option<Uuid>,
    ) -> Result<RunView, Error> {
        let mut pending = self
            .take(id)
            .ok_or_else(|| Error::NotFound("This request is no longer waiting.".into()))?;
        let tools = self.clone();
        detached(async move {
            if !approve {
                return Ok(tools.close(pending, ToolStatus::Denied, device).await);
            }
            pending.view.run.status = ToolStatus::Running;
            pending.view.run.decided_by = device;
            // Recorded first. What cannot be recorded does not happen.
            if let Err(error) = tools.0.store.update_tool_run(&pending.view.run).await {
                tools.close(pending, ToolStatus::Cancelled, device).await;
                return Err(audit(error));
            }
            // Things may have changed while the user was deciding.
            let unchanged = limited(tools.examine(&pending.call)).await.and_then(|now| {
                match now.windows == pending.windows {
                    true => Ok(()),
                    false => Err(Error::Blocked(
                        "The windows have changed since you were asked, so nothing was done."
                            .into(),
                    )),
                }
            });
            let view = match unchanged {
                Ok(()) => tools.run(pending.view, &pending.call).await,
                Err(error) => {
                    finish(&mut pending.view, Err(error));
                    tools.record(&pending.view).await;
                    pending.view
                }
            };
            let _ = pending.decided.send(view.clone());
            Ok(view)
        })
        .await
    }

    /// Adds what is only known while a request is waiting.
    pub fn view(&self, run: ToolRun) -> RunView {
        let detail = self.pending().get(&run.id).map(|p| p.view.detail.clone());
        RunView {
            detail: detail.flatten(),
            ..run.into()
        }
    }

    fn pending(&self) -> MutexGuard<'_, HashMap<Uuid, Pending>> {
        self.0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self, id: Uuid) -> Option<Pending> {
        self.pending().remove(&id)
    }

    /// Ends a request without doing it.
    async fn close(&self, pending: Pending, status: ToolStatus, device: Option<Uuid>) -> RunView {
        let mut view = pending.view;
        view.run.status = status;
        view.run.decided_by = device;
        view.run.finished_at = Some(now_ms());
        view.detail = None;
        self.record(&view).await;
        let _ = pending.decided.send(view.clone());
        view
    }

    async fn record(&self, view: &RunView) {
        if let Err(error) = self.0.store.update_tool_run(&view.run).await {
            eprintln!("[jarvis-agent] could not update the audit log: {error}");
        }
    }

    async fn run(&self, mut view: RunView, call: &Call) -> RunView {
        let result = limited(async {
            let _permit = self.0.running.acquire().await;
            self.execute(call).await
        })
        .await;
        finish(&mut view, result);
        self.record(&view).await;
        view
    }

    fn authorize(&self, call: &Call) -> Result<(), Error> {
        match (self.0.access, call) {
            (Access::Full, _) | (Access::ReadOnly, Call::Query(_)) => Ok(()),
            _ => Err(Error::Blocked(
                "JARVIS is not allowed to change anything. JARVIS_TOOLS controls this.".into(),
            )),
        }
    }

    /// Checks that what a call refers to exists and may be used, and says what
    /// that is.
    async fn examine(&self, call: &Call) -> Result<Affected, Error> {
        let platform = &self.0.platform;
        match call {
            Call::Query(_) => Ok(Affected::default()),
            Call::File(action) => {
                self.locate(action)?;
                Ok(Affected::default())
            }
            Call::Act(
                Action::FocusWindow { address }
                | Action::CloseWindow { address }
                | Action::MoveWindow { address, .. },
            ) => platform
                .desktop()
                .await?
                .windows
                .iter()
                .find(|window| window.address == *address)
                .map(|window| Affected::windows([window]))
                .ok_or_else(|| Error::NotFound("There is no window with that address.".into())),
            Call::Act(Action::LaunchApp { app_id }) => {
                self.app(app_id).await?;
                Ok(Affected::default())
            }
            Call::Act(Action::QuitApp { app_id, force }) => {
                let app = self.app(app_id).await?;
                let windows = platform.desktop().await?.windows;
                let own = |window: &&Window| app.windows.contains(&window.address);
                let pids: Vec<i32> = windows.iter().filter(own).map(|w| w.pid).collect();
                if pids.is_empty() {
                    return Err(Error::NotFound(format!(
                        "{} has no open windows.",
                        app.name
                    )));
                }
                // One process can serve several apps, which would end together.
                let affected = |w: &&Window| own(w) || *force && pids.contains(&w.pid);
                Ok(Affected::windows(windows.iter().filter(affected)))
            }
            Call::Act(Action::ControlService { service, .. }) => {
                let services = self.services().await?;
                if services.iter().any(|s| s.name == *service && s.protected) {
                    return Err(Error::Blocked(
                        "Your session depends on this service, so JARVIS leaves it alone.".into(),
                    ));
                }
                services
                    .iter()
                    .find(|known| known.name == *service)
                    .map(|known| Affected {
                        detail: Some(known.description.clone()),
                        ..Affected::default()
                    })
                    .ok_or_else(|| Error::NotFound("There is no service with that name.".into()))
            }
            Call::Act(_) => Ok(Affected::default()),
        }
    }

    async fn services(&self) -> Result<Vec<crate::Service>, Error> {
        let mut services = self.0.platform.services().await?;
        for service in &mut services {
            service.protected = PROTECTED_SERVICES
                .iter()
                .any(|prefix| service.name.starts_with(prefix));
        }
        Ok(services)
    }

    async fn app(&self, id: &str) -> Result<crate::App, Error> {
        let apps = self.0.platform.apps().await?;
        apps.into_iter()
            .find(|app| app.id == id)
            .ok_or_else(|| Error::NotFound("There is no app with that app_id.".into()))
    }

    fn locate(&self, action: &FileAction) -> Result<Located, Error> {
        let files = &self.0.files;
        Ok(match action {
            FileAction::CreateFolder { path } => Located::Create(files.resolve(path)?),
            FileAction::MoveFile { from, to } => {
                let (from, to) = files.resolve_move(from, to)?;
                Located::Move(from, to)
            }
            FileAction::TrashFile { path } => Located::Trash(files.resolve_existing(path)?),
        })
    }

    async fn execute(&self, call: &Call) -> Result<Value, Error> {
        let platform = &self.0.platform;
        let files = &self.0.files;
        match call {
            Call::Query(Query::SystemStatus {}) => value(platform.hardware().await?),
            Call::Query(Query::ListWindows {}) => value(platform.desktop().await?),
            Call::Query(Query::AudioStatus {}) => value(platform.audio().await?),
            Call::Query(Query::NetworkStatus {}) => value(platform.network().await?),
            Call::Query(Query::FindApps { query }) => {
                let query = query.trim().to_lowercase();
                let mut apps = platform.apps().await?;
                apps.retain(|app| match query.as_str() {
                    "" => !app.windows.is_empty(),
                    query => {
                        app.name.to_lowercase().contains(query)
                            || app.id.to_lowercase().contains(query)
                            || app
                                .description
                                .as_ref()
                                .is_some_and(|d| d.to_lowercase().contains(query))
                    }
                });
                // Matches in the name before matches in the description.
                apps.sort_by_key(|app| !app.name.to_lowercase().contains(&query));
                let more = apps.len() > MAX_LISTED;
                apps.truncate(MAX_LISTED);
                Ok(json!({"apps": apps, "more": more}))
            }
            Call::Query(Query::ListServices { query }) => {
                let query = query.as_deref().unwrap_or("").trim().to_lowercase();
                let mut services = self.services().await?;
                services.retain(|service| match query.as_str() {
                    "" => matches!(service.state.as_str(), "active" | "failed"),
                    query => {
                        service.name.to_lowercase().contains(query)
                            || service.description.to_lowercase().contains(query)
                    }
                });
                services.sort_by_key(|service| service.state != "failed");
                let more = services.len() > MAX_LISTED;
                services.truncate(MAX_LISTED);
                Ok(json!({"services": services, "more": more}))
            }
            Call::Query(Query::SearchFiles { query }) => {
                let (files, query) = (files.clone(), query.clone());
                blocking(move || Ok(files.search(&query))).await
            }
            Call::Act(action) => platform.act(action).await,
            Call::File(action) => match self.locate(action)? {
                Located::Create(path) => files.create_folder(&path),
                Located::Move(from, to) => files.rename(&from, &to),
                Located::Trash(path) => {
                    platform.trash(&path).await?;
                    Ok(json!({"trashed": files.display(&path)}))
                }
            },
        }
    }
}

enum Located {
    Create(std::path::PathBuf),
    Move(std::path::PathBuf, std::path::PathBuf),
    Trash(std::path::PathBuf),
}

fn value(data: impl Serialize) -> Result<Value, Error> {
    serde_json::to_value(data).map_err(|e| Error::Failed(e.to_string()))
}

fn audit(error: StoreError) -> Error {
    Error::Failed(format!(
        "not done, because it could not be recorded: {error}"
    ))
}

fn finish(view: &mut RunView, result: Result<Value, Error>) {
    view.detail = None;
    view.run.finished_at = Some(now_ms());
    match result {
        Ok(result) => {
            view.run.status = ToolStatus::Done;
            view.result = Some(result);
        }
        Err(error) => {
            if let Error::Failed(detail) = &error {
                eprintln!("[jarvis-agent] {} failed: {detail}", view.run.tool);
            }
            view.run.status = ToolStatus::Failed;
            view.run.error = Some(error.message());
        }
    }
}

async fn limited<T>(work: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    time::timeout(EXECUTION_TIME, work)
        .await
        .unwrap_or(Err(Error::TimedOut))
}

/// Finishes even if nobody waits for the outcome any more.
async fn detached<T: Send + 'static>(
    work: impl Future<Output = Result<T, Error>> + Send + 'static,
) -> Result<T, Error> {
    tokio::spawn(work)
        .await
        .unwrap_or_else(|e| Err(Error::Failed(e.to_string())))
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| Err(Error::Failed(e.to_string())))
}

/// One line for the approval prompt and the audit log. Leaves out window
/// titles, search words and message texts, which can be private.
fn summary(call: &Call) -> String {
    let on = |on: bool| if on { "on" } else { "off" };
    let text = match call {
        Call::Query(query) => match query {
            Query::SystemStatus {} => "Check the hardware".into(),
            Query::ListWindows {} => "Look at the open windows".into(),
            Query::FindApps { .. } => "Look for apps".into(),
            Query::AudioStatus {} => "Check the audio".into(),
            Query::NetworkStatus {} => "Check the network".into(),
            Query::ListServices { .. } => "Look at the services".into(),
            Query::SearchFiles { .. } => "Search for files".into(),
        },
        Call::Act(action) => match action {
            Action::LaunchApp { app_id } => format!("Start {app_id}"),
            Action::QuitApp {
                app_id,
                force: false,
            } => format!("Close all windows of {app_id}"),
            Action::QuitApp { app_id, .. } => format!("Force {app_id} to quit without saving"),
            Action::FocusWindow { .. } => "Focus a window".into(),
            Action::CloseWindow { .. } => "Close a window".into(),
            Action::MoveWindow { workspace, .. } => {
                format!("Move a window to workspace {workspace}")
            }
            Action::SwitchWorkspace { workspace } => format!("Switch to workspace {workspace}"),
            Action::SetVolume { device, percent } => {
                format!("Set the {} volume to {percent}%", device.name())
            }
            Action::SetMute { device, muted } => {
                let verb = if *muted { "Mute" } else { "Unmute" };
                format!("{verb} the {}", device.name())
            }
            Action::SetWifi { enabled } => format!("Turn Wi-Fi {}", on(*enabled)),
            Action::ControlService { service, action } => {
                let verb = match action {
                    ServiceAction::Start => "Start",
                    ServiceAction::Stop => "Stop",
                    ServiceAction::Restart => "Restart",
                };
                format!("{verb} the service {service}")
            }
            Action::Notify { .. } => "Show a notification".into(),
        },
        Call::File(action) => match action {
            FileAction::CreateFolder { path } => format!("Create the folder {path}"),
            FileAction::MoveFile { from, to } => format!("Move {from} to {to}"),
            FileAction::TrashFile { path } => format!("Move {path} to the trash"),
        },
    };
    // Nothing invisible that could make it look like something else.
    text.chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}'))
        .take(2200)
        .collect()
}
