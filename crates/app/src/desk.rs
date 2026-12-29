// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window's commands work with: open archives, the drafts file and the connections to other apps.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use antimatter_core::apps;
use antimatter_core::error::{Result, refused};
use antimatter_core::paths::Paths;
use antimatter_core::setup;
use antimatter_core::store::Store;
use antimatter_net::update::{self, Source};
use serde::Serialize;

const PATIENCE: Duration = Duration::from_secs(10);
/// More drafts than this is not something a person typed.
const DRAFTS_LIMIT: usize = 20_000_000;

pub struct Desk {
    pub paths: Paths,
    /// Archives that no command is using, so that a slow search does not hold up the rest.
    idle: Mutex<Vec<Store>>,
    drafts: Mutex<()>,
    update: Mutex<Option<Progress>>,
}

/// Bytes of an update that is being downloaded.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Progress {
    done: u64,
    size: u64,
}

fn is_language(code: &str) -> bool {
    (2..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desk {
    pub fn new(paths: Paths) -> Self {
        Desk { paths, idle: Mutex::default(), drafts: Mutex::default(), update: Mutex::default() }
    }

    /// Runs `work` on an open archive. One that failed is closed, in case the failure was its own.
    pub fn with<T>(&self, work: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        let ready = lock(&self.idle).pop();
        let store = match ready {
            Some(store) => store,
            None => Store::open(self.paths.clone(), PATIENCE)?,
        };
        let done = work(&store)?;
        lock(&self.idle).push(store);
        Ok(done)
    }

    fn drafts_file(&self) -> PathBuf {
        self.paths.home.join("drafts.json")
    }

    /// Text that was typed but not saved, as the window last handed it over.
    pub fn drafts(&self) -> Result<String> {
        let _one = lock(&self.drafts);
        match fs::read_to_string(self.drafts_file()) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn keep_drafts(&self, text: &str) -> Result<()> {
        if text.len() > DRAFTS_LIMIT {
            return Err(refused("drafts_too_long", "The unsaved texts are too long to keep."));
        }
        let _one = lock(&self.drafts);
        self.replace("drafts.json", text)
    }

    /// The language chosen in the settings, or nothing before a choice. Being unable to read it must not keep
    /// the window from opening, so that counts as no choice.
    pub fn language(&self) -> String {
        let text = fs::read_to_string(self.paths.home.join("language")).unwrap_or_default();
        let code = text.trim();
        if is_language(code) { code.to_owned() } else { String::new() }
    }

    pub fn keep_language(&self, code: &str) -> Result<()> {
        if !is_language(code) {
            return Err(refused("no_language", "This is not a language code."));
        }
        let _one = lock(&self.drafts);
        self.replace("language", code)
    }

    /// Writes beside the file and renames, so a crash leaves the old content.
    fn replace(&self, name: &str, text: &str) -> Result<()> {
        let (file, part) = (self.paths.home.join(name), self.paths.home.join(format!("{name}.partial")));
        fs::create_dir_all(&self.paths.home)?;
        fs::write(&part, text)?;
        fs::rename(part, file)?;
        Ok(())
    }

    /// The command line program that ships beside the app.
    pub fn shipped(&self) -> Result<PathBuf> {
        let name = format!("antimatter{}", std::env::consts::EXE_SUFFIX);
        let file = std::env::current_exe()?.with_file_name(name);
        if file.is_file() {
            Ok(file)
        } else {
            Err(refused("no_program", format!("The Antimatter program is missing: {}", file.display())))
        }
    }

    pub fn progress(&self) -> Option<Progress> {
        *lock(&self.update)
    }

    /// Whether a newer version than `current` was put in place; it runs after the next start.
    pub fn fetch_update(&self, current: &str) -> Result<bool> {
        {
            let mut running = lock(&self.update);
            if running.is_some() {
                return Ok(false); // the one already on its way starts the app anew
            }
            *running = Some(Progress { done: 0, size: 0 });
        }
        let done = self.replace_programs(current);
        *lock(&self.update) = None;
        done
    }

    fn replace_programs(&self, current: &str) -> Result<bool> {
        let source = Source::ours()?;
        let Some(update) = source.check(current)? else {
            return Ok(false);
        };
        let size = update.size();
        source.fetch(&self.paths, &update, &|done| *lock(&self.update) = Some(Progress { done, size }))?;
        let app = std::env::current_exe()?;
        let Some(folder) = app.parent() else {
            return Err(refused("no_program", "The folder of Antimatter was not found."));
        };
        update::install(&self.paths, &update, folder)?;
        self.replace("updated", &update.version)?;
        Ok(true)
    }

    /// After an update the new app gives the connected apps the new program. Says whether it did.
    /// If that fails, the settings show that the connected apps still run the older one.
    pub fn finish_update(&self, current: &str) -> bool {
        let marker = self.paths.home.join("updated");
        let Ok(version) = fs::read_to_string(&marker) else {
            return false;
        };
        let _ = fs::remove_file(marker);
        version == current && self.shipped().is_ok_and(|program| apps::update(&self.paths, &program).is_ok())
    }

    /// What the first start owes the user: every AI app on the computer connected, without a manual step.
    /// A failure shows in the settings as an app that is not connected, with its button.
    pub fn settle_in(&self) {
        let Ok(program) = self.shipped() else {
            return;
        };
        if let Some(folder) = program.parent() {
            let _ = setup::keep_app_folder(&self.paths, folder);
        }
        let _ = apps::connect_first_time(&self.paths, &program);
    }

    pub fn connected(&self) -> bool {
        setup::connected(&self.paths)
    }

    /// Whether the connected apps run another version of the program than the one that came with the app.
    pub fn outdated(&self) -> bool {
        let same = || -> Result<bool> {
            let (ours, theirs) = (self.shipped()?, setup::program(&self.paths));
            Ok(fs::metadata(&ours)?.len() == fs::metadata(&theirs)?.len() && fs::read(ours)? == fs::read(theirs)?)
        };
        apps::list(&self.paths).iter().any(|app| app.connected) && !same().unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk(folder: &std::path::Path) -> Desk {
        Desk::new(Paths {
            home: folder.join("home"),
            claude: folder.join("claude"),
            claude_json: folder.join("claude/.claude.json"),
            app_data: Vec::new(),
            apps: antimatter_core::paths::AppFolders::default(),
            project: folder.to_owned(),
        })
    }

    #[test]
    fn drafts_come_back_as_they_were_and_replace_the_older_ones() {
        let folder = tempfile::tempdir().unwrap();
        let desk = desk(folder.path());
        assert_eq!(desk.drafts().unwrap(), "");
        desk.keep_drafts("{\"a\":1}").unwrap();
        desk.keep_drafts("{\"b\":\"ş\"}").unwrap();
        assert_eq!(desk.drafts().unwrap(), "{\"b\":\"ş\"}");
        assert!(!folder.path().join("home/drafts.json.partial").exists());
    }

    #[test]
    fn the_chosen_language_is_remembered_and_anything_else_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let desk = desk(folder.path());
        assert_eq!(desk.language(), "");
        desk.keep_language("de").unwrap();
        assert!(desk.keep_language("../x").is_err());
        assert_eq!(desk.language(), "de");
        fs::write(folder.path().join("home/language"), "<b>").unwrap();
        assert_eq!(desk.language(), "");
    }

    #[test]
    fn an_update_is_finished_once_and_only_by_the_version_it_brought() {
        let folder = tempfile::tempdir().unwrap();
        let desk = desk(folder.path());
        assert!(!desk.finish_update("1.0.0"));
        desk.replace("updated", "2.0.0").unwrap();
        assert!(!desk.finish_update("1.0.0"));
        assert!(!folder.path().join("home/updated").exists());
        assert!(desk.progress().is_none());
    }

    #[test]
    fn an_archive_is_used_again_after_success_and_closed_after_failure() {
        let folder = tempfile::tempdir().unwrap();
        let desk = desk(folder.path());
        desk.with(|s| s.overview()).unwrap();
        assert_eq!(lock(&desk.idle).len(), 1);
        assert!(desk.with(|s| s.chat_brain("missing")).is_err());
        assert_eq!(lock(&desk.idle).len(), 0);
        desk.with(|s| s.overview()).unwrap();
    }
}
