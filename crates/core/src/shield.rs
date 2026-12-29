// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping secrets out of the archive: what is known as a secret now, but was not when it was stored.

use rusqlite::{Connection, params};

use crate::brain::Forgotten;
use crate::error::{Result, refused};
use crate::purge::{IN_TRASH, changing, keys, settled};
use crate::store::{Store, body, leave_index, pack, rewrite, unpack};
use crate::text::{now, redact};

/// Raised whenever `redact` learns new shapes, so that the app can suggest another look.
pub(crate) const SHAPES: u32 = 4;
const CHECKED: &str = "shield_checked";

/// The records with secrets in them. Says where they are, never what they are.
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Leaks {
    /// Hand it back to [`Store::mask_leaks`].
    pub count: usize,
    /// The newest of the messages, notes and brains.
    pub newest: Vec<i64>,
}

/// When the archive was last found or made clean.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Shield {
    pub checked: i64,
    /// Whether more kinds of secrets are known since then.
    pub outdated: bool,
}

/// One hidden value can bring another into view, so this goes on until nothing changes.
pub(crate) fn clean(text: &str) -> String {
    let mut text = redact(text);
    for _ in 0..2 {
        let next = redact(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text
}

/// Whether the text holds something the shield would mask, for text that is about to leave this computer.
pub fn holds_secret(text: &str) -> bool {
    leaks(text)
}

fn leaks(text: &str) -> bool {
    redact(text) != text
}

struct Found {
    messages: Vec<i64>,
    versions: Vec<i64>,
    titles: Vec<String>,
    /// Names of files a chat changed.
    paths: Vec<String>,
    /// Rows and entries of the trash.
    trash: Vec<i64>,
    entries: Vec<i64>,
}

impl Found {
    fn count(&self) -> usize {
        self.messages.len() + self.versions.len() + self.titles.len() + self.paths.len() + self.trash.len()
    }
}

fn collect(db: &Connection, settled: &[i64], last: i64) -> Result<Found> {
    let mut there = db.prepare("SELECT 1 FROM messages WHERE id=? AND size>0")?;
    let mut messages = Vec::new();
    for id in settled.iter().copied().chain(changing(db, &leaks, last)?) {
        if there.exists([id])? {
            messages.push(id);
        }
    }
    let versions = keys(db, "SELECT id, text FROM brain_history", &leaks)?;
    let titles = keys(db, "SELECT session, title FROM titles", &leaks)?;
    let paths = keys(db, "SELECT DISTINCT path, path FROM touched", &leaks)?;
    let trash = keys(db, IN_TRASH, &leaks)?;
    let entries = keys(db, "SELECT n, title FROM trash", &leaks)?;
    Ok(Found { messages, versions, titles, paths, trash, entries })
}

impl Store {
    /// Whether there are backups. They are copies from earlier and keep what is hidden or deleted here.
    pub fn has_backups(&self) -> bool {
        std::fs::read_dir(self.paths.home.join("backups"))
            .is_ok_and(|files| files.flatten().any(|f| f.path().extension().is_some_and(|x| x == "db")))
    }

    pub fn shield(&self) -> Result<Option<Shield>> {
        let Some(saved) = self.setting(CHECKED)? else { return Ok(None) };
        let (shapes, checked) = saved.split_once(' ').unwrap_or_default();
        let outdated = shapes.parse() != Ok(SHAPES);
        Ok(checked.parse().ok().map(|checked| Shield { checked, outdated }))
    }

    fn mark_clean(&self) -> Result<()> {
        self.set_setting(CHECKED, Some(&format!("{SHAPES} {}", now())))
    }

    /// Looks through the whole archive for secrets. Changes no record.
    pub fn find_leaks(&self) -> Result<Leaks> {
        let last = self.newest_id()?;
        let found = collect(&self.db, &settled(&self.paths, &leaks, last)?, last)?;
        if found.count() == 0 {
            self.mark_clean()?;
        }
        let mut newest = found.messages.clone();
        newest.sort_unstable_by(|a, b| b.cmp(a));
        newest.truncate(20);
        Ok(Leaks { count: found.count(), newest })
    }

    /// Hides the secrets in the records found before, for good; the rest of each record stays. Refuses
    /// when there are not exactly `expected`, the number the user agreed to.
    pub fn mask_leaks(&self, expected: usize) -> Result<Forgotten> {
        let last = self.newest_id()?;
        let settled = settled(&self.paths, &leaks, last)?;
        let done = self.forget(|tx| {
            let found = collect(tx, &settled, last)?;
            if found.count() != expected {
                let text = format!("{} records have secrets now, not {expected}. Look again first.", found.count());
                return Err(refused("count_changed", text));
            }
            leave_index(tx, &found.messages)?;
            for &id in &found.messages {
                rewrite(tx, id, &clean(&body(tx, id)?))?;
                // A window that still shows the old brain must not be able to save it again.
                tx.execute("UPDATE messages SET ts=max(ts+1, ?) WHERE id=? AND role=7", params![now(), id])?;
            }
            for id in &found.versions {
                let old: String = tx.query_row("SELECT text FROM brain_history WHERE id=?", [id], |r| r.get(0))?;
                tx.execute("UPDATE brain_history SET text=? WHERE id=?", params![clean(&old), id])?;
            }
            for session in &found.titles {
                let old: String = tx.query_row("SELECT title FROM titles WHERE session=?", [session], |r| r.get(0))?;
                tx.execute("UPDATE titles SET title=? WHERE session=?", params![clean(&old), session])?;
            }
            for path in &found.paths {
                tx.execute(
                    "INSERT INTO touched SELECT session, ?, id FROM touched WHERE path=?
                     ON CONFLICT DO UPDATE SET id=max(id, excluded.id)",
                    [&clean(path), path],
                )?;
                tx.execute("DELETE FROM touched WHERE path=?", [path])?;
            }
            for k in &found.trash {
                let old = tx.query_row("SELECT text FROM trash_rows WHERE k=?", [k], |r| unpack(r.get_ref(0)?))?;
                tx.execute("UPDATE trash_rows SET text=? WHERE k=?", params![pack(&clean(&old)), k])?;
            }
            for n in &found.entries {
                let old: String = tx.query_row("SELECT title FROM trash WHERE n=?", [n], |r| r.get(0))?;
                tx.execute("UPDATE trash SET title=? WHERE n=?", params![clean(&old), n])?;
            }
            Ok(found.count())
        })?;
        self.mark_clean()?;
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_stays_clean() {
        for text in ["password: hunter2hunter2 token=abc123def456ghi", "ordinary words", "--api-key 'a1b2c3d4e5f6'"] {
            assert!(!leaks(&clean(text)), "{}", clean(text));
        }
    }
}
