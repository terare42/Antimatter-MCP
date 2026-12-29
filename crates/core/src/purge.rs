// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Deleting everything that contains a given text: a leaked key, a name, an address.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};

use crate::brain::Forgotten;
use crate::error::{Result, refused};
use crate::paths::Paths;
use crate::store::{Store, erase, leave_index, reader, rewrite, unpack};
use crate::text::now;
use crate::trash::settle;

/// Shorter texts are in almost every message.
pub const SHORTEST: usize = 3;
pub const LONGEST: usize = 1000;
/// Stands where the text was, in brains and summaries.
const GAP: &str = "[deleted]";
const THREADS: usize = 8;
const STEP: i64 = 2000;

/// What contains the text.
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Traces {
    /// Every record that contains it, older versions of brains, chat titles and the trash included. Hand it
    /// back to [`Store::forget_text`].
    pub count: usize,
    /// How many of them are brains or summaries, which lose only the text itself.
    pub kept: usize,
    /// The newest of the messages, notes and brains.
    pub newest: Vec<i64>,
}

/// Finds the text in any case, as it was written and as it looks inside the JSON of a tool call.
fn pattern(text: &str) -> Result<Regex> {
    let text = text.trim();
    let size = text.chars().count();
    if size < SHORTEST {
        return Err(refused("short_text", format!("The text needs at least {SHORTEST} characters.")));
    }
    let long = || refused("long_text", format!("The text can have at most {LONGEST} characters. Give a part of it."));
    if size > LONGEST {
        return Err(long());
    }
    let quoted = serde_json::Value::from(text).to_string();
    let inside = &quoted[1..quoted.len() - 1];
    // The escaped form first: where both fit, it is the longer one.
    Regex::new(&format!("(?i){}|{}", regex::escape(inside), regex::escape(text))).map_err(|_| long())
}

/// Whether a text is one of those looked for.
pub(crate) type Wanted<'a> = &'a (dyn Fn(&str) -> bool + Sync);

/// The messages up to `last` that contain it. Reads the whole archive, so several threads share the work.
/// Notes and brains can change under the same number and are left to [`changing`].
pub(crate) fn settled(paths: &Paths, wanted: Wanted<'_>, last: i64) -> Result<Vec<i64>> {
    let next = AtomicI64::new(0);
    let run = || -> Result<Vec<i64>> {
        let db = reader(paths)?;
        let mut rows = db.prepare(
            "SELECT b.id, b.text FROM bodies b JOIN messages m ON m.id=b.id WHERE b.id>?1 AND b.id<=?2 AND m.role<6",
        )?;
        let mut out = Vec::new();
        loop {
            let from = next.fetch_add(STEP, Ordering::Relaxed);
            if from >= last {
                return Ok(out);
            }
            let mut rows = rows.query([from, last.min(from + STEP)])?;
            while let Some(row) = rows.next()? {
                if wanted(&unpack(row.get_ref(1)?)?) {
                    out.push(row.get(0)?);
                }
            }
        }
    };
    let results: Mutex<Vec<Result<Vec<i64>>>> = Mutex::default();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|s| {
        for _ in 0..cores.min(THREADS) {
            s.spawn(|| {
                let one = run();
                results.lock().unwrap_or_else(PoisonError::into_inner).push(one);
            });
        }
    });
    let results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
    Ok(results.into_iter().collect::<Result<Vec<_>>>()?.concat())
}

/// The notes and brains that contain it, and the messages that came after `last`.
pub(crate) fn changing(db: &Connection, wanted: Wanted<'_>, last: i64) -> Result<Vec<i64>> {
    let mut rows = db.prepare(
        "SELECT b.id, b.text FROM bodies b JOIN messages m ON m.id=b.id WHERE m.role>=6
         UNION ALL SELECT b.id, b.text FROM bodies b JOIN messages m ON m.id=b.id WHERE b.id>? AND m.role<6",
    )?;
    let mut rows = rows.query([last])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        if wanted(&unpack(row.get_ref(1)?)?) {
            out.push(row.get(0)?);
        }
    }
    Ok(out)
}

/// Keys of the rows whose text contains it.
pub(crate) fn keys<K: rusqlite::types::FromSql>(db: &Connection, sql: &str, wanted: Wanted<'_>) -> Result<Vec<K>> {
    let mut rows = db.prepare(sql)?;
    let mut rows = rows.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let text = row.get_ref(1)?;
        if text != rusqlite::types::ValueRef::Null && wanted(&unpack(text)?) {
            out.push(row.get(0)?);
        }
    }
    Ok(out)
}

/// Messages, versions, titles and paths in the trash.
pub(crate) const IN_TRASH: &str = "SELECT k, text FROM trash_rows WHERE part<=3";

struct Found {
    /// Deleted whole.
    whole: Vec<i64>,
    /// Brains and summaries, with whether it is a brain.
    parts: Vec<(i64, bool)>,
    versions: Vec<i64>,
    titles: Vec<String>,
    /// Rows and entries of the trash.
    trash: Vec<i64>,
    entries: Vec<i64>,
}

impl Found {
    fn count(&self) -> usize {
        self.whole.len() + self.parts.len() + self.versions.len() + self.titles.len() + self.trash.len()
    }
}

fn collect(db: &Connection, find: &Regex, settled: &[i64], last: i64) -> Result<Found> {
    let wanted = |text: &str| find.is_match(text);
    let (mut whole, mut parts) = (Vec::new(), Vec::new());
    let mut role = db.prepare("SELECT role FROM messages WHERE id=? AND size>0")?;
    for id in settled.iter().copied().chain(changing(db, &wanted, last)?) {
        match role.query_row([id], |r| r.get::<_, i64>(0)).optional()? {
            Some(kind @ (4 | 7)) => parts.push((id, kind == 7)),
            Some(_) => whole.push(id),
            None => {} // deleted in the meantime
        }
    }
    let versions = keys(db, "SELECT id, text FROM brain_history", &wanted)?;
    let titles = keys(db, "SELECT session, title FROM titles", &wanted)?;
    let trash = keys(db, IN_TRASH, &wanted)?;
    let entries = keys(db, "SELECT n, title FROM trash", &wanted)?;
    Ok(Found { whole, parts, versions, titles, trash, entries })
}

impl Store {
    pub(crate) fn newest_id(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT coalesce(max(id),0) FROM messages", [], |r| r.get(0))?)
    }

    /// Counts what [`Store::forget_text`] would delete. Changes nothing.
    pub fn find_text(&self, text: &str) -> Result<Traces> {
        let find = pattern(text)?;
        self.sync(Some(Duration::from_secs(3)))?;
        let last = self.newest_id()?;
        let found = collect(&self.db, &find, &settled(&self.paths, &|t| find.is_match(t), last)?, last)?;
        let mut newest: Vec<i64> = found.whole.iter().copied().chain(found.parts.iter().map(|p| p.0)).collect();
        newest.sort_unstable_by(|a, b| b.cmp(a));
        newest.truncate(20);
        Ok(Traces { count: found.count(), kept: found.parts.len(), newest })
    }

    /// Deletes every record that contains the text, for good. Brains and summaries keep the rest of
    /// what they say. Refuses when there are not exactly `expected`, the number the user agreed to.
    pub fn forget_text(&self, text: &str, expected: usize) -> Result<Forgotten> {
        let find = pattern(text)?;
        // What is not in the archive yet would bring the text back.
        if !self.sync(Some(Duration::from_secs(20)))? {
            return Err(refused("catching_up", "The archive is still taking in chats. Try again in a minute."));
        }
        let last = self.newest_id()?;
        let settled = settled(&self.paths, &|t| find.is_match(t), last)?;
        self.forget(|tx| {
            let found = collect(tx, &find, &settled, last)?;
            if found.count() != expected {
                let text =
                    format!("{} records contain this text now, not {expected}. Look again first.", found.count());
                return Err(refused("count_changed", text));
            }
            for &(id, is_brain) in &found.parts {
                let old = crate::store::body(tx, id)?;
                leave_index(tx, &[id])?;
                rewrite(tx, id, &find.replace_all(&old, GAP))?;
                if is_brain {
                    // A window that still shows the old text must not be able to save it again.
                    tx.execute("UPDATE messages SET ts=max(ts+1, ?) WHERE id=?", params![now(), id])?;
                }
            }
            erase(tx, &found.whole, true)?;
            for id in &found.versions {
                tx.execute("DELETE FROM brain_history WHERE id=?", [id])?;
            }
            for session in &found.titles {
                tx.execute("DELETE FROM titles WHERE session=?", [session])?;
            }
            for path in keys::<String>(tx, "SELECT DISTINCT path, path FROM touched", &|t| find.is_match(t))? {
                tx.execute("DELETE FROM touched WHERE path=?", [path])?;
            }
            for k in &found.trash {
                tx.execute("DELETE FROM trash_rows WHERE k=?", [k])?;
            }
            for n in &found.entries {
                tx.execute("UPDATE trash SET title='' WHERE n=?", [n])?;
            }
            for key in keys::<i64>(tx, "SELECT key, error FROM failures", &|t| find.is_match(t))? {
                tx.execute("DELETE FROM failures WHERE key=?", [key])?;
            }
            settle(tx)?;
            Ok(found.count())
        })
    }
}
