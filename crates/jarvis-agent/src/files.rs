//! Finding and organising files, inside the user's own folders only.
//!
//! Hidden files are out of reach everywhere. That is where programs keep
//! credentials, and settings that make them run things.

use std::{
    collections::VecDeque,
    fs, io,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::Error;

const MAX_RESULTS: usize = 20;
const MAX_SCANNED: usize = 200_000;
const MAX_SEARCH_TIME: Duration = Duration::from_secs(5);
/// Large, and full of files that nobody looks for by name.
const SKIPPED: [&str; 2] = ["node_modules", "target"];

pub struct Files {
    /// Canonical paths.
    roots: Vec<PathBuf>,
    home: Option<PathBuf>,
}

impl Files {
    /// Folders that do not exist are left out.
    pub fn new(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let home = dirs::home_dir().and_then(|home| home.canonicalize().ok());
        let mut found: Vec<PathBuf> = Vec::new();
        for root in roots {
            if let Ok(root) = root.canonicalize()
                && !found.contains(&root)
            {
                found.push(root);
            }
        }
        Self { roots: found, home }
    }

    /// Documents, downloads and so on.
    pub fn user_folders() -> Self {
        let home = dirs::home_dir();
        Self::new(
            [
                dirs::desktop_dir(),
                dirs::document_dir(),
                dirs::download_dir(),
                dirs::picture_dir(),
                dirs::audio_dir(),
                dirs::video_dir(),
            ]
            .into_iter()
            .flatten()
            // A folder that was removed can be configured as the home folder.
            .filter(|folder| Some(folder) != home.as_ref()),
        )
    }

    /// Shortens a path for people to read.
    pub fn display(&self, path: &Path) -> String {
        match self.home.as_ref().and_then(|h| path.strip_prefix(h).ok()) {
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// Turns a path from a model into one that is safe to use. The folder it is
    /// in must exist. The last part is not followed if it is a link.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, Error> {
        let path = match (path.strip_prefix("~/"), &self.home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(path),
        };
        if !path.is_absolute() {
            return Err(Error::Invalid("Paths must start with / or ~/.".into()));
        }
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(Error::Blocked("Paths cannot contain `..`.".into()));
        }
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(self.outside());
        };
        // Checked before touching the disk too, so that the answer does not
        // reveal which files exist elsewhere.
        let resolved = parent.canonicalize().map(|parent| parent.join(name));
        let inside = |path: &Path| {
            self.roots.iter().any(|root| {
                path.strip_prefix(root).is_ok_and(|rest| {
                    rest.components().next().is_some()
                        && !rest.components().any(|part| hidden(part.as_os_str()))
                })
            })
        };
        match resolved {
            Ok(path) if inside(&path) => Ok(path),
            Err(_) if inside(&path) => Err(Error::NotFound("That folder does not exist.".into())),
            _ => Err(self.outside()),
        }
    }

    pub fn resolve_existing(&self, path: &str) -> Result<PathBuf, Error> {
        let path = self.resolve(path)?;
        match path.symlink_metadata() {
            Ok(_) => Ok(path),
            Err(_) => Err(Error::NotFound(format!(
                "{} does not exist.",
                self.display(&path)
            ))),
        }
    }

    /// Where a move would end up. An existing folder means into that folder.
    pub fn resolve_move(&self, from: &str, to: &str) -> Result<(PathBuf, PathBuf), Error> {
        let from = self.resolve_existing(from)?;
        // A root is a fine place to move something into.
        let folder = match (to.strip_prefix("~/"), &self.home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(to),
        };
        let mut to = match folder.canonicalize() {
            Ok(folder) if self.roots.contains(&folder) => folder,
            _ => self.resolve(to)?,
        };
        // Only a real folder: a link could lead anywhere.
        if to.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
            to.push(from.file_name().expect("resolved paths have a name"));
        }
        if to.symlink_metadata().is_ok() {
            return Err(self.exists(&to));
        }
        Ok((from, to))
    }

    pub fn create_folder(&self, path: &Path) -> Result<Value, Error> {
        fs::create_dir(path).map_err(|e| self.explain(e, path))?;
        Ok(json!({"created": self.display(path)}))
    }

    pub fn rename(&self, from: &Path, to: &Path) -> Result<Value, Error> {
        rename_new(from, to).map_err(|e| self.explain(e, to))?;
        Ok(json!({"moved_to": self.display(to)}))
    }

    /// Finds names that contain every word. Blocks, but not for long.
    pub fn search(&self, query: &str) -> Value {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let deadline = Instant::now() + MAX_SEARCH_TIME;
        let mut folders: VecDeque<PathBuf> = self.roots.iter().cloned().collect();
        let mut results = Vec::new();
        let mut scanned = 0;
        // Nearest first, as those are the ones people put there themselves.
        while let Some(folder) = folders.pop_front() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                scanned += 1;
                if results.len() == MAX_RESULTS
                    || scanned > MAX_SCANNED
                    || Instant::now() > deadline
                {
                    return json!({"files": results, "more": true});
                }
                let name = entry.file_name();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if hidden(&name) {
                    continue;
                }
                let lower = name.to_string_lossy().to_lowercase();
                if words.iter().all(|word| lower.contains(word)) {
                    let meta = entry.metadata().ok();
                    let modified = meta.as_ref().and_then(|meta| {
                        let time = meta.modified().ok()?;
                        Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs())
                    });
                    results.push(json!({
                        "path": self.display(&entry.path()),
                        "folder": kind.is_dir(),
                        "bytes": meta.filter(|_| kind.is_file()).map(|meta| meta.len()),
                        "modified": modified,
                    }));
                }
                // Links are not followed, so there are no loops or ways out.
                if kind.is_dir() && !SKIPPED.contains(&lower.as_str()) {
                    folders.push_back(entry.path());
                }
            }
        }
        json!({"files": results, "more": false})
    }

    fn outside(&self) -> Error {
        let roots: Vec<String> = self.roots.iter().map(|root| self.display(root)).collect();
        Error::Blocked(match roots.as_slice() {
            [] => "JARVIS has no folders it may use.".into(),
            _ => format!(
                "JARVIS can only use visible files inside {}.",
                roots.join(", ")
            ),
        })
    }

    fn exists(&self, path: &Path) -> Error {
        Error::Blocked(format!("{} already exists.", self.display(path)))
    }

    fn explain(&self, error: io::Error, path: &Path) -> Error {
        match error.kind() {
            io::ErrorKind::AlreadyExists => self.exists(path),
            io::ErrorKind::CrossesDevices => {
                Error::Blocked("Moving between disks is not supported.".into())
            }
            io::ErrorKind::PermissionDenied => {
                Error::Blocked(format!("No permission to change {}.", self.display(path)))
            }
            _ => Error::Failed(error.to_string()),
        }
    }
}

fn hidden(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

/// Fails if the target exists, even if it was created a moment ago.
#[cfg(target_os = "linux")]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    Ok(renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?)
}

#[cfg(not(target_os = "linux"))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn stays_inside_its_folders() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        for folder in ["docs/sub/.git", "docs/.ssh", "private"] {
            fs::create_dir_all(base.join(folder)).unwrap();
        }
        fs::write(base.join("private/key"), "").unwrap();
        fs::write(base.join("docs/a.txt"), "a").unwrap();
        std::os::unix::fs::symlink(base.join("private"), base.join("docs/link")).unwrap();
        let files = Files::new([base.join("docs"), base.join("missing")]);
        let at = |path: &str| format!("{}/{path}", base.display());

        assert!(files.resolve(&at("docs/new")).is_ok());
        assert!(files.resolve(&at("docs/sub/new")).is_ok());
        for blocked in [
            "docs",
            "private/key",
            "docs/../private/key",
            "docs/link/key",
            "docs/.ssh",
            "docs/.ssh/id",
            "docs/sub/.git/config",
            "docsx",
        ] {
            let result = files.resolve(&at(blocked));
            assert!(matches!(result, Err(Error::Blocked(_))), "{blocked}");
        }
        assert!(matches!(files.resolve("/"), Err(Error::Blocked(_))));
        assert!(matches!(files.resolve("a.txt"), Err(Error::Invalid(_))));

        // A link into a forbidden folder is no way to move things there.
        let into_link = files.resolve_move(&at("docs/a.txt"), &at("docs/link"));
        assert!(matches!(into_link, Err(Error::Blocked(_))));
    }

    #[test]
    fn moves_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        fs::create_dir(base.join("sub")).unwrap();
        fs::write(base.join("a"), "a").unwrap();
        fs::write(base.join("b"), "b").unwrap();
        let files = Files::new([base.clone()]);
        let at = |path: &str| base.join(path).display().to_string();

        assert!(files.resolve_move(&at("a"), &at("b")).is_err());
        // Even if `b` had appeared after the check.
        assert!(files.rename(&base.join("a"), &base.join("b")).is_err());
        assert_eq!(fs::read(base.join("b")).unwrap(), b"b");

        let (from, to) = files.resolve_move(&at("a"), &at("sub")).unwrap();
        assert_eq!(to, base.join("sub/a"));
        files.rename(&from, &to).unwrap();
        assert!(!base.join("a").exists());
        // Back into the root itself.
        assert!(files.resolve_move(&at("sub/a"), &at("")).is_ok());
    }

    #[test]
    fn finds_names_with_every_word() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir_all(base.join("x/node_modules")).unwrap();
        fs::create_dir_all(base.join(".hidden")).unwrap();
        for name in [
            "x/Tax Return 2025.pdf",
            "x/node_modules/tax return",
            ".hidden/tax return",
            "tax.txt",
        ] {
            fs::write(base.join(name), "").unwrap();
        }
        let found = Files::new([base.to_owned()]).search("return TAX");
        let found = found["files"].as_array().unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0]["path"].as_str().unwrap().ends_with("2025.pdf"));
    }
}
