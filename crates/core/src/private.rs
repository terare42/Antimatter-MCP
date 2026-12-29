// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chats and folders of which nothing is kept.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::error::{Result, refused};
use crate::paths::folder_key;
use crate::store::{Store, set_setting, setting};

const FOLDERS: &str = "private_folders";
const MOST: usize = 200;
/// Every record of a chat asks for the same few folders.
const FRESH: Duration = Duration::from_secs(5);
static REAL: LazyLock<Mutex<HashMap<String, (Instant, String)>>> = LazyLock::new(Mutex::default);

pub(crate) fn folders(db: &Connection) -> Result<Vec<String>> {
    Ok(setting(db, FOLDERS)?.and_then(|list| serde_json::from_str(&list).ok()).unwrap_or_default())
}

/// Whether the folder, or one above it, is in the list.
pub(crate) fn covers(folders: &[String], cwd: &str) -> bool {
    if folders.is_empty() || cwd.is_empty() {
        return false;
    }
    let within = |here: &str, folder: &str| {
        here.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
    };
    let here = folder_key(Path::new(plain(cwd)));
    if folders.iter().any(|f| within(&here, f)) {
        return true;
    }
    let real = real_key(cwd);
    folders.iter().any(|f| within(&real, &real_key(f)))
}

/// Without the sign Windows puts before a long path.
fn plain(path: &str) -> &str {
    path.strip_prefix(r"\\?\").filter(|rest| rest.as_bytes().get(1) == Some(&b':')).unwrap_or(path)
}

/// Where a path leads once links and short names are followed. What is gone keeps its name.
fn real_key(path: &str) -> String {
    let path = plain(path);
    // Asking for a path of another computer would sign in there.
    if path.starts_with(r"\\") || path.starts_with("//") {
        return folder_key(Path::new(path));
    }
    let mut known = REAL.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, key)) = known.get(path)
        && at.elapsed() < FRESH
    {
        return key.clone();
    }
    let whole = Path::new(path);
    let real = whole.ancestors().find_map(|above| {
        let real = above.canonicalize().ok()?;
        Some(real.join(whole.strip_prefix(above).ok()?))
    });
    let key = real.map_or_else(|| folder_key(whole), |real| folder_key(Path::new(plain(&real.to_string_lossy()))));
    if known.len() > 1000 {
        known.clear();
    }
    known.insert(path.to_owned(), (Instant::now(), key.clone()));
    key
}

pub(crate) fn is_private(db: &Connection, session: &str, cwd: &str) -> Result<bool> {
    let main = session.split(':').next().unwrap_or(session);
    for id in [session, main] {
        if setting(db, &format!("skip:{id}"))?.is_some() {
            return Ok(true);
        }
    }
    Ok(covers(&folders(db)?, cwd))
}

impl Store {
    /// The folders whose chats are not archived.
    pub fn private_folders(&self) -> Result<Vec<String>> {
        folders(&self.db)
    }

    /// Adds a folder to the list, or takes it off. What was archived before stays.
    pub fn set_private_folder(&self, folder: &str, private: bool) -> Result<Vec<String>> {
        let path = Path::new(plain(folder.trim()));
        let key = folder_key(path);
        // "C:" or "/" would switch the whole archive off by a slip.
        if !path.is_absolute() || key.split(['/', '\\']).filter(|p| !p.is_empty()).count() < 2 {
            return Err(refused("bad_folder", format!("Give the full path of a folder, not \"{folder}\".")));
        }
        self.write(|tx| {
            let mut list = folders(tx)?;
            list.retain(|f| *f != key);
            if private {
                if list.len() >= MOST {
                    return Err(refused("too_many", format!("No more than {MOST} folders can be kept out.")));
                }
                list.push(key);
                list.sort();
            }
            let text = (!list.is_empty()).then(|| serde_json::Value::from(list.clone()).to_string());
            set_setting(tx, FOLDERS, text.as_deref())?;
            Ok(list)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write as _;
    use std::time::Duration;

    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::paths::{AppFolders, Paths};

    const CHAT: &str = "11111111-2222-3333-4444-666666666666";

    pub(crate) fn world() -> (TempDir, Store) {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("claude/projects/p")).unwrap();
        std::fs::create_dir_all(root.join("work/deeper")).unwrap();
        let paths = Paths {
            home: root.join("home"),
            claude: root.join("claude"),
            claude_json: root.join("claude.json"),
            app_data: Vec::new(),
            apps: AppFolders::default(),
            project: root.join("work"),
        };
        let store = Store::open(paths, Duration::from_secs(5)).unwrap();
        (dir, store)
    }

    fn write(dir: &TempDir, store: &Store, records: &[serde_json::Value]) {
        let path = dir.path().join(format!("claude/projects/p/{CHAT}.jsonl"));
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        for record in records {
            writeln!(file, "{record}").unwrap();
        }
        drop(file); // Windows shows the new size only then
        assert!(store.sync(Some(Duration::from_secs(20))).unwrap());
    }

    #[test]
    fn a_new_title_of_a_private_chat_is_not_kept() {
        let (dir, store) = world();
        let work = dir.path().join("work");
        let said = json!({"type": "user", "uuid": "a", "sessionId": CHAT, "cwd": work,
            "timestamp": "2026-12-01T10:00:00Z", "message": {"content": "hello"}});
        let title = |text: &str| json!({"type": "custom-title", "sessionId": CHAT, "customTitle": text});
        write(&dir, &store, &[said, title("Open")]);
        store.set_private_folder(&work.to_string_lossy(), true).unwrap();
        write(&dir, &store, &[title("Secret merger")]);
        let kept: String = store.db.query_row("SELECT title FROM titles", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, "Open");
    }

    #[test]
    fn another_way_to_write_the_folder_is_the_same_folder() {
        let (dir, store) = world();
        let (work, link) = (dir.path().join("work"), dir.path().join("link"));
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&link, &work])
                .output()
                .unwrap()
                .status
                .success()
        );
        #[cfg(unix)]
        std::os::unix::fs::symlink(&work, &link).unwrap();
        let inside = |path: &Path| store.is_private("x", &path.join("deeper").to_string_lossy()).unwrap();
        let mark = |path: &Path, on: bool| store.set_private_folder(&path.to_string_lossy(), on).unwrap();
        mark(&work, true);
        assert!(inside(&work) && inside(&link));
        assert!(inside(&link.join("gone since")));
        if cfg!(windows) {
            assert!(inside(Path::new(&format!(r"\\?\{}", work.display()))));
        }
        mark(&work, false);
        assert!(!inside(&link));
        mark(&link, true);
        assert!(inside(&work) && inside(&link));
        assert!(!store.is_private("x", &dir.path().to_string_lossy()).unwrap());
    }
}
