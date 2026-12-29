// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Warns before a command runs that failed the last time it was run here.

use rusqlite::{OptionalExtension as _, params};

use crate::error::Result;
use crate::ingest::stable_hash;
use crate::ledger::Entry;
use crate::paths::Paths;
use crate::private::is_private;
use crate::store::{Store, reader, setting};
use crate::text::{head, now, redact};

/// How much of an error is kept.
const KEEP: usize = 600;
/// Failures older than this say nothing any more.
const DAYS: i64 = 90;

/// A command that failed the last time.
#[derive(Debug)]
pub struct Warning {
    pub error: String,
    /// How often it ended in this error.
    pub times: i64,
    pub ts: i64,
    /// What solved such an error before.
    pub lessons: Vec<Entry>,
}

/// A command is remembered by its number only: what was typed is not stored a second time.
fn key(project: &str, command: &str) -> i64 {
    let command = command.split_whitespace().collect::<Vec<_>>().join(" ");
    stable_hash(format!("{project}\0{command}").as_bytes())
}

/// Whether two errors are the same but for times, line numbers and the like.
fn alike(a: &str, b: &str) -> bool {
    let plain = |t: &str| t.chars().filter(|c| !c.is_ascii_digit() && !c.is_whitespace()).take(200).collect::<String>();
    plain(a) == plain(b)
}

/// Whether anything is known about this command. Asked before every command, so it only looks up one row.
pub fn failed_before(paths: &Paths, project: &str, command: &str) -> Result<bool> {
    let db = reader(paths)?;
    let table = db.prepare("SELECT 1 FROM sqlite_master WHERE name='failures'")?.exists([])?;
    Ok(table && db.prepare("SELECT 1 FROM failures WHERE key=?")?.exists([key(project, command)])?)
}

impl Store {
    pub fn note_failure(&self, session: &str, project: &str, cwd: &str, command: &str, error: &str) -> Result<()> {
        let error = redact(error.trim());
        let error = head(&error, KEEP);
        if command.trim().is_empty() || error.is_empty() {
            return Ok(());
        }
        self.write(|tx| {
            if Self::is_held(tx)? || is_private(tx, session, cwd)? {
                return Ok(());
            }
            let key = key(project, command);
            let before: Option<(String, i64)> = tx
                .query_row("SELECT error, times FROM failures WHERE key=?", [key], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let times = before.filter(|(old, _)| alike(old, error)).map_or(1, |(_, n)| n + 1);
            tx.execute(
                "INSERT INTO failures VALUES(?,?,?,?,0,?) ON CONFLICT(key) DO UPDATE SET
                 session=excluded.session, error=excluded.error, failed=excluded.failed, tried=0, times=excluded.times",
                params![key, session, error, now(), times],
            )?;
            Ok(())
        })
    }

    /// What to say before the command runs. Says nothing where it is not sure, and each thing once.
    pub fn warning(&self, session: &str, project: &str, command: &str) -> Result<Option<Warning>> {
        if self.setting("recall_off")?.is_some() {
            return Ok(None);
        }
        let key = key(project, command);
        let row = self.write(|tx| {
            let row: Option<(String, String, i64, i64, i64)> = tx
                .query_row("SELECT session, error, failed, tried, times FROM failures WHERE key=?", [key], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })
                .optional()?;
            let Some((from, error, failed, tried, times)) = row else { return Ok(None) };
            if tried > failed {
                // It ran again and did not fail.
                tx.execute("DELETE FROM failures WHERE key=?", [key])?;
                return Ok(None);
            }
            tx.execute("UPDATE failures SET tried=? WHERE key=?", params![now().max(failed + 1), key])?;
            Ok(Some((from, error, failed, times)))
        })?;
        let Some((from, error, ts, times)) = row else { return Ok(None) };
        let lessons = self.lessons_for(session, &error)?;
        // This chat has seen its own errors already.
        if lessons.is_empty() && (times < 2 || from == session) {
            return Ok(None);
        }
        let said = self.write(|tx| {
            Ok(tx.execute("INSERT OR IGNORE INTO recalled VALUES(?,?)", params![session, key | i64::MIN])? == 0)
        })?;
        Ok((!said).then_some(Warning { error, times, ts, lessons }))
    }

    pub(crate) fn trim_failures(&self) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM failures WHERE failed<?", [now() - DAYS * 86_400_000])?;
            Ok(())
        })
    }

    /// Whether the user wants nothing kept of this chat.
    pub fn is_private(&self, session: &str, cwd: &str) -> Result<bool> {
        is_private(&self.db, session, cwd)
    }

    pub fn is_paused(&self) -> Result<bool> {
        Ok(setting(&self.db, "paused")?.is_some())
    }
}
