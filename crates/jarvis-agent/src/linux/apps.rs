//! Installed applications, from their desktop entries.

use std::{
    collections::BTreeMap,
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{bus::Bus, hyprland, services};
use crate::{App, Error, Window};

#[derive(Debug, Default, PartialEq)]
struct Entry {
    name: String,
    comment: Option<String>,
    exec: String,
    try_exec: Option<String>,
    window_class: Option<String>,
    terminal: bool,
    hidden: bool,
}

fn parse(text: &str, desktop: &str) -> Option<Entry> {
    let mut entry = Entry::default();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        let value = value.trim_start();
        let lists_desktop = || {
            value
                .split(';')
                .any(|name| name.eq_ignore_ascii_case(desktop))
        };
        match key.trim_end() {
            "Type" if value != "Application" => return None,
            "Name" => entry.name = unescape(value),
            "Comment" => entry.comment = Some(unescape(value)),
            "Exec" => entry.exec = unescape(value),
            "TryExec" => entry.try_exec = Some(unescape(value)),
            "StartupWMClass" => entry.window_class = Some(value.to_owned()),
            "Terminal" => entry.terminal = value == "true",
            "Hidden" | "NoDisplay" => entry.hidden |= value == "true",
            "OnlyShowIn" => entry.hidden |= !lists_desktop(),
            "NotShowIn" => entry.hidden |= lists_desktop(),
            _ => {}
        }
    }
    (!entry.name.is_empty() && !entry.exec.is_empty()).then_some(entry)
}

fn unescape(value: &str) -> String {
    let mut result = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('s') => result.push(' '),
                Some('n') => result.push('\n'),
                Some('t') => result.push('\t'),
                Some('r') => result.push('\r'),
                Some('\\') => result.push('\\'),
                Some(other) => result.extend(['\\', other]),
                None => {}
            },
            c => result.push(c),
        }
    }
    result
}

/// Splits an `Exec` line into arguments as its specification says to, dropping
/// the places for files. There is no shell syntax in it.
fn arguments(entry: &Entry) -> Option<Vec<String>> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut chars = entry.exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                current.get_or_insert_default();
            }
            '\\' if quoted => current.get_or_insert_default().push(chars.next()?),
            ' ' | '\t' if !quoted => arguments.extend(current.take()),
            '%' => match chars.next()? {
                '%' => current.get_or_insert_default().push('%'),
                'c' => current.get_or_insert_default().push_str(&entry.name),
                _ => {}
            },
            c => current.get_or_insert_default().push(c),
        }
    }
    arguments.extend(current);
    (!quoted && !arguments.is_empty()).then_some(arguments)
}

/// Finds a program the way a shell would.
fn program(name: &str) -> Option<PathBuf> {
    let runnable = |path: &PathBuf| {
        fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| path.is_absolute() && runnable(path));
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|folder| folder.join(name))
        .find(runnable)
}

/// Every visible entry by its ID. The user's own replace the system's.
fn entries() -> BTreeMap<String, Entry> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let system = env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|folders| !folders.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut found = BTreeMap::new();
    for folder in dirs::data_dir()
        .into_iter()
        .chain(env::split_paths(&system))
    {
        let folder = folder.join("applications");
        collect(&folder, "", &desktop, &mut found);
    }
    found
        .into_iter()
        .filter_map(|(id, entry)| Some((id, entry?)))
        .filter(|(_, entry)| {
            !entry.hidden
                && entry
                    .try_exec
                    .as_deref()
                    .is_none_or(|p| program(p).is_some())
        })
        .collect()
}

/// Unusable entries are kept as None, as they still replace later ones.
fn collect(
    folder: &Path,
    prefix: &str,
    desktop: &str,
    found: &mut BTreeMap<String, Option<Entry>>,
) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        let name = file.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".desktop") {
            found
                .entry(format!("{prefix}{id}"))
                .or_insert_with(|| parse(&fs::read_to_string(path).ok()?, desktop));
        } else if prefix.len() < 100 && file.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect(&path, &format!("{prefix}{name}-"), desktop, found);
        }
    }
}

/// Whether a window class is that of an app. Apps that do not say which class
/// they use nearly always use their ID or the last part of it.
fn owns(id: &str, entry: &Entry, class: &str) -> bool {
    match &entry.window_class {
        Some(own) if own.eq_ignore_ascii_case(class) => true,
        _ => {
            id.eq_ignore_ascii_case(class)
                || id
                    .rsplit('.')
                    .next()
                    .is_some_and(|last| last.eq_ignore_ascii_case(class))
        }
    }
}

pub fn list(windows: &[Window]) -> Vec<App> {
    let mut apps: Vec<App> = entries()
        .into_iter()
        .map(|(id, entry)| App {
            windows: windows
                .iter()
                .filter(|window| owns(&id, &entry, &window.app))
                .map(|window| window.address.clone())
                .collect(),
            id,
            name: entry.name,
            description: entry.comment,
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

pub async fn launch(session: &Bus, id: &str) -> Result<Value, Error> {
    let entry = entries()
        .remove(id)
        .ok_or_else(|| Error::NotFound("There is no app with that app_id.".into()))?;
    let mut command = arguments(&entry)
        .ok_or_else(|| Error::Unavailable(format!("{} cannot be started.", entry.name)))?;
    if entry.terminal {
        let terminal = [
            ("xdg-terminal-exec", None),
            ("kitty", None),
            ("foot", None),
            ("alacritty", Some("-e")),
            ("konsole", Some("-e")),
        ]
        .into_iter()
        .find(|(name, _)| program(name).is_some())
        .ok_or_else(|| {
            Error::Unavailable("This app needs a terminal, and none is known.".into())
        })?;
        let prefix = [Some(terminal.0), terminal.1];
        command.splice(0..0, prefix.into_iter().flatten().map(str::to_owned));
    }
    let path = program(&command[0])
        .ok_or_else(|| Error::Unavailable(format!("{} is not fully installed.", entry.name)))?;
    command[0] = path.to_string_lossy().into_owned();

    let unit = format!("app-jarvis-{}.service", Uuid::new_v4().simple());
    services::start_program(session, &unit, &entry.name, &command).await?;
    Ok(json!({"started": entry.name}))
}

pub async fn quit(id: &str, force: bool) -> Result<Value, Error> {
    let windows = hyprland::desktop().await?.windows;
    let entry = entries()
        .remove(id)
        .ok_or_else(|| Error::NotFound("There is no app with that app_id.".into()))?;
    let own: Vec<&Window> = windows
        .iter()
        .filter(|window| owns(id, &entry, &window.app))
        .collect();
    let addresses: Vec<String> = own.iter().map(|window| window.address.clone()).collect();
    if !force {
        return hyprland::close(&addresses).await;
    }
    let mut pids: Vec<i32> = own.iter().map(|window| window.pid).collect();
    pids.sort_unstable();
    pids.dedup();
    // Below 2 would mean the first process, or whole groups of them.
    for pid in pids
        .into_iter()
        .filter(|pid| *pid > 1)
        .filter_map(Pid::from_raw)
    {
        kill_process(pid, Signal::TERM)
            .map_err(|e| Error::Failed(format!("could not end process: {e}")))?;
    }
    hyprland::still_open(&addresses).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "# comment\n[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\n\
        Exec=files --new-window %U\nStartupWMClass=Files\n[Desktop Action x]\nName=Other\nExec=other\n";

    #[test]
    fn reads_the_main_group_only() {
        let entry = parse(ENTRY, "Hyprland").unwrap();
        assert_eq!((entry.name.as_str(), entry.hidden), ("Files", false));
        assert_eq!(arguments(&entry).unwrap(), ["files", "--new-window"]);

        let with = |line: &str| parse(&ENTRY.replace("Type=Application", line), "Hyprland");
        assert!(with("Type=Link").is_none());
        assert!(with("NoDisplay=true").unwrap().hidden);
        assert!(with("OnlyShowIn=KDE;GNOME;").unwrap().hidden);
        assert!(!with("OnlyShowIn=KDE;Hyprland;").unwrap().hidden);
        assert!(with("NotShowIn=Hyprland").unwrap().hidden);
    }

    #[test]
    fn splits_commands_without_a_shell() {
        let split = |exec: &str| {
            arguments(&Entry {
                exec: unescape(exec),
                name: "App".into(),
                ..Entry::default()
            })
        };
        let quoted = split(r#""/opt/My App/run" --x="a b" "say \\"hi\\"" 100%% %f"#).unwrap();
        assert_eq!(quoted, ["/opt/My App/run", "--x=a b", "say \"hi\"", "100%"]);
        // Meaningless without a shell, and passed on as they are.
        assert_eq!(split("a; rm $(b)").unwrap(), ["a;", "rm", "$(b)"]);
        assert_eq!(split("\"unfinished"), None);
        assert_eq!(split("%U"), None);
    }

    #[test]
    fn recognises_windows() {
        let entry = parse(ENTRY, "").unwrap();
        assert!(owns("org.example.files", &entry, "files"));
        assert!(owns(
            "org.kde.dolphin",
            &Entry::default(),
            "org.kde.dolphin"
        ));
        assert!(owns("org.kde.dolphin", &Entry::default(), "dolphin"));
        assert!(!owns("org.kde.dolphin", &Entry::default(), "kate"));
    }
}
