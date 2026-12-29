// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whole copies of the archive: listing them, going back to one, deleting one, and starting over.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};

use crate::brain::Forgotten;
use crate::error::{Result, refused};
use crate::store::{
    SCHEMA_VERSION, SCRUBBED, Store, add_later_tables, add_shard, new_words_round, set_setting, setting,
};
use crate::trash::SKIPPED;

/// The archive grows while the user thinks it over, by about this much at most.
const GROWTH: i64 = 1_000;
/// What the user set stays as it is when an older copy comes back.
const KEPT: &str = r"key IN ('paused','recall_off','lang','private_folders') OR key LIKE 'gemini\_%' ESCAPE '\'";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Copy {
    pub name: String,
    /// When it was made, in milliseconds.
    pub ts: i64,
    pub bytes: u64,
}

/// What [`Store::forget_everything`] did.
#[derive(Debug, PartialEq, Eq)]
pub struct Emptied {
    pub gone: Forgotten,
    /// The copy made first, unless none was wanted.
    pub backup: Option<PathBuf>,
}

impl Store {
    pub(crate) fn backup_folder(&self) -> PathBuf {
        self.paths.home.join("backups")
    }

    /// The backups, the newest first.
    pub fn backups(&self) -> Result<Vec<Copy>> {
        let files = match fs::read_dir(self.backup_folder()) {
            Ok(files) => files,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut out = Vec::new();
        for file in files.flatten() {
            let Ok(name) = file.file_name().into_string() else { continue };
            let Ok(about) = file.metadata() else { continue };
            if !about.is_file() || !name.starts_with("archive-") || !name.ends_with(".db") {
                continue;
            }
            let ts = about.modified().map_or(0, |t| chrono::DateTime::<chrono::Local>::from(t).timestamp_millis());
            out.push(Copy { name, ts, bytes: about.len() });
        }
        out.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(out)
    }

    /// Only names that [`Store::backups`] lists are accepted, so no other file can be reached.
    fn backup_path(&self, name: &str) -> Result<PathBuf> {
        if self.backups()?.iter().any(|b| b.name == name) {
            return Ok(self.backup_folder().join(name));
        }
        Err(refused("no_backup", format!("There is no backup called {name}.")))
    }

    /// Deletes the file of one backup for good.
    pub fn delete_backup(&self, name: &str) -> Result<()> {
        Ok(fs::remove_file(self.backup_path(name)?)?)
    }

    /// Goes back to a backup. The archive as it is now is backed up first; returns that copy.
    pub fn restore_backup(&self, name: &str) -> Result<PathBuf> {
        let from = self.backup_path(name)?;
        let source = Connection::open_with_flags(&from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: i64 = source.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 || version > SCHEMA_VERSION || !source.prepare("SELECT 1 FROM shards")?.exists([])? {
            return Err(refused("bad_backup", "This file is not a backup this version can read."));
        }
        // The archive has no triggers and no views; in a file that somebody else made they could run anything.
        let foreign = source.prepare("SELECT 1 FROM sqlite_master WHERE type IN ('trigger','view')")?.exists([])?;
        let sound: String = source.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if foreign || sound != "ok" {
            return Err(refused("bad_backup", "This backup is damaged or was changed. Nothing was restored."));
        }
        let now = self.backup()?;
        // A chat that is left out stays left out, unless that was only because it lies in the trash.
        let keep: Vec<(String, String)> = self
            .db
            .prepare(&format!(
                "SELECT key, value FROM settings WHERE {KEPT} OR (key LIKE 'skip:%' AND NOT EXISTS(
                   SELECT 1 FROM trash t WHERE t.kind='chat' AND t.session=substr(key,6) AND NOT EXISTS(
                     SELECT 1 FROM trash_rows r WHERE r.n=t.n AND r.part={SKIPPED})))"
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut target = Connection::open(self.paths.database())?;
        target.busy_timeout(Duration::from_secs(5))?;
        {
            let copy = Backup::new(&source, &mut target)?;
            let start = Instant::now();
            // In one step, so that no other program ever sees half of it.
            while copy.step(-1)? != StepResult::Done {
                if start.elapsed() > Duration::from_secs(30) {
                    return Err(refused("busy", "Another program is using the archive. Try again in a minute."));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        add_later_tables(&mut target)?;
        drop(target);
        self.write(|tx| {
            tx.execute(
                &format!(
                    "DELETE FROM settings WHERE {KEPT} OR (key LIKE 'skip:%' AND NOT EXISTS(
                       SELECT 1 FROM trash t WHERE t.kind='chat' AND t.session=substr(key,6)))"
                ),
                [],
            )?;
            for (key, value) in &keep {
                set_setting(tx, key, Some(value))?;
            }
            // Copies are written anew when they are made, so they have no old text in gaps.
            set_setting(tx, SCRUBBED, Some("1"))?;
            new_words_round(tx)
        })?;
        self.forget(|_| Ok(0))?;
        Ok(now)
    }

    /// How many messages, notes and brains there are. Hand it to [`Store::forget_everything`].
    pub fn everything(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT coalesce(sum(count),0) FROM sessions", [], |r| r.get(0))?)
    }

    /// Empties the archive: chats, notes, brains, usage and trash. The settings and the list of tools
    /// stay, and so does the knowledge of what was read, so that old chats are not archived again.
    /// Unless it is `for_good`, a backup is made first, and nothing is deleted when that fails.
    pub fn forget_everything(&self, agreed: i64, for_good: bool) -> Result<Emptied> {
        if !self.sync(Some(Duration::from_secs(20)))? {
            return Err(refused("catching_up", "The archive is still taking in chats. Try again in a minute."));
        }
        let check = |now: i64| {
            // Fewer records than agreed, or many more, means the number is not about this archive.
            let most = GROWTH.min(20.max(agreed / 10));
            if agreed < 0 || !now.checked_sub(agreed).is_some_and(|more| (0..=most).contains(&more)) {
                let text = format!("The archive has {now} records now, not {agreed}. Look again first.");
                return Err(refused("count_changed", text));
            }
            Ok(())
        };
        check(self.everything()?)?;
        let backup = if for_good { None } else { Some(self.backup()?) };
        let gone = self.forget(|tx| {
            let count: i64 = tx.query_row("SELECT coalesce(sum(count),0) FROM sessions", [], |r| r.get(0))?;
            check(count)?;
            let shards: Vec<i64> =
                tx.prepare("SELECT n FROM shards")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            for n in shards {
                tx.execute_batch(&format!("DROP TABLE fts_{n}"))?;
            }
            tx.execute_batch(
                "DELETE FROM shards; DELETE FROM bodies; DELETE FROM messages WHERE role>=6;
                 UPDATE messages SET size=0 WHERE size>0;
                 UPDATE sessions SET asked=NULL, first_ts=0, last_ts=0, first_id=0, last_id=0, live_id=0,
                   count=0, chars=0, folds=0;
                 DELETE FROM brain_history; DELETE FROM titles; DELETE FROM touched; DELETE FROM recalled;
                 DELETE FROM usage; DELETE FROM served; DELETE FROM ledger; DELETE FROM trash_rows; DELETE FROM trash;
                 DELETE FROM failures; DELETE FROM settled;",
            )?;
            add_shard(tx, 1, 0)?;
            new_words_round(tx)?;
            // The file is written anew afterwards, which gives its space back to the disk.
            let wrote_anew = setting(tx, SCRUBBED)?;
            if wrote_anew.is_some() {
                set_setting(tx, SCRUBBED, None)?;
            }
            Ok(usize::try_from(count).unwrap_or_default())
        })?;
        Ok(Emptied { gone, backup })
    }
}
