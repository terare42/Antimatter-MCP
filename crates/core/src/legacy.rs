// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Takes over the archive of ClaudeContext, the Python program Antimatter grew out of.

use std::fs::File;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::error::{Result, refused};
use crate::ingest::tail_hash;
use crate::paths::project_key;
use crate::shield::clean;
use crate::store::{
    GENERAL, Kind, NewMessage, NewSession, Role, Store, add_message, check_known, session_number, set_setting, setting,
};
use crate::text::parse_time;

/// Messages per transaction, so that a large archive does not have to fit into the log.
const STEP: i64 = 5000;

impl Store {
    /// Copies an old archive into this one, which must still be empty. Numbers stay the same, because
    /// brains and notes refer to messages by them. Returns the number of messages taken over.
    pub fn import_legacy(&self, file: &Path) -> Result<i64> {
        let old = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let columns = "SELECT 1 FROM pragma_table_info('messages') WHERE name='text'";
        if old.query_row(columns, [], |_| Ok(())).optional()?.is_none() {
            return Err(refused("not_legacy", "This is not a ClaudeContext archive."));
        }
        // An import that broke off goes on where it stopped. As long as `legacy_at` is set, nobody else
        // adds messages; it is set together with the check, so that no server can get in between.
        let mut at: i64 = self.write(|tx| {
            if let Some(at) = setting(tx, "legacy_at")? {
                return Ok(at.parse().unwrap_or(0));
            }
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM messages)", [], |r| r.get(0))? {
                return Err(refused("not_empty", "The archive already holds messages, and their numbers would clash."));
            }
            set_setting(tx, "legacy_at", Some("0"))?;
            Ok(0)
        })?;
        let mut read = old.prepare(
            "SELECT m.id, m.uuid, m.ts, m.role, m.text, s.id, s.cwd, s.project FROM messages m JOIN sessions s ON s.id=m.session
             WHERE m.id>? AND m.session<>'catalog' ORDER BY m.id LIMIT ?",
        )?;
        loop {
            let last = self.write(|tx| {
                let mut last = at;
                let mut rows = read.query([at, STEP])?;
                while let Some(r) = rows.next()? {
                    let (session, cwd, project): (String, String, String) = (r.get(5)?, r.get(6)?, r.get(7)?);
                    let (uuid, ts, role, text): (String, String, String, String) =
                        (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
                    last = r.get(0)?;
                    let (kind, parent) = match session.split_once(":agent-") {
                        Some((parent, _)) => (Kind::Agent, Some(parent)),
                        None if session.starts_with("notes:") => (Kind::Notes, None),
                        None if session.starts_with("brain:") => (Kind::Brain, None),
                        None => (Kind::Chat, None),
                    };
                    let project = if project == GENERAL { project } else { project_key(Path::new(&cwd)) };
                    let id = if kind == Kind::Notes { format!("notes:{project}") } else { session.clone() };
                    let n = session_number(tx, &NewSession { id: &id, project: &project, cwd: &cwd, kind, parent })?;
                    let text = clean(&text.replace('\0', "")); // older versions knew fewer kinds of secrets
                    let role = Role::from_name(&role);
                    if text.is_empty() {
                        // Deleted by the user: the empty row keeps it from being archived again.
                        let added = tx
                            .prepare_cached("INSERT OR IGNORE INTO messages VALUES(?,?,?,?,?,0)")?
                            .execute(params![last, uuid, n, parse_time(&ts), role as i64])?;
                        if added == 0 {
                            check_known(tx, &uuid)?;
                        }
                        continue;
                    }
                    let mut new = NewMessage::new(&uuid, parse_time(&ts), role, &text);
                    new.id = Some(last);
                    add_message(tx, n, new)?;
                }
                set_setting(tx, "legacy_at", Some(&last.to_string()))?;
                Ok(last)
            })?;
            if last == at {
                break;
            }
            at = last;
        }
        drop(read);
        self.write(|tx| {
            let copy = |from: &str, to: &str| -> Result<()> {
                let mut rows = old.prepare(from)?;
                let width = rows.column_count();
                let mut rows = rows.query([])?;
                while let Some(r) = rows.next()? {
                    let values = (0..width).map(|i| r.get::<_, Value>(i)).collect::<rusqlite::Result<Vec<_>>>()?;
                    tx.prepare_cached(to)?.execute(rusqlite::params_from_iter(values))?;
                }
                Ok(())
            };
            let mut titles = old.prepare("SELECT session, title FROM titles")?;
            let mut rows = titles.query([])?;
            while let Some(r) = rows.next()? {
                let (session, title): (String, String) = (r.get(0)?, r.get(1)?);
                tx.execute("INSERT OR IGNORE INTO titles VALUES(?,?)", params![session, clean(&title)])?;
            }
            copy("SELECT session, id FROM recalled", "INSERT OR IGNORE INTO recalled VALUES(?,?)")?;
            copy(
                "SELECT key, value FROM settings WHERE key IN ('paused','recall_off') OR key LIKE 'skip:%'",
                "INSERT OR IGNORE INTO settings VALUES(?,?)",
            )?;
            let mut history = old.prepare("SELECT session, ts, text FROM brain_history ORDER BY id")?;
            let mut rows = history.query([])?;
            while let Some(r) = rows.next()? {
                let (session, ts, text): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
                tx.execute(
                    "INSERT INTO brain_history(session, ts, text) VALUES(?,?,?)",
                    params![session, parse_time(&ts), clean(&text)],
                )?;
            }
            // Where reading had got to. A file that is gone or changed is simply read again.
            let mut files = old.prepare("SELECT path, offset FROM files WHERE path NOT LIKE 'catalog:%'")?;
            let mut rows = files.query([])?;
            while let Some(r) = rows.next()? {
                let (path, offset): (String, i64) = (r.get(0)?, r.get(1)?);
                let Ok(mut file) = File::open(&path) else { continue };
                if file.metadata().is_ok_and(|m| m.len() >= offset as u64)
                    && let Ok(tail) = tail_hash(&mut file, offset as u64)
                {
                    tx.execute("INSERT OR IGNORE INTO files VALUES(?,?,?)", params![path, offset, tail])?;
                }
            }
            set_setting(tx, "legacy_at", None)?;
            Ok(())
        })?;
        Ok(self.db.query_row("SELECT count(*) FROM messages WHERE size>0", [], |r| r.get(0))?)
    }
}
