// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Written memory: notes, a brain per chat, one brain for all, and deleting.

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Result, refused};
use crate::store::{
    GENERAL, Kind, NewMessage, NewSession, Role, Store, add_message, body, remove, rewrite, session_number, set_setting,
};
use crate::text::{now, redact};

/// A brain is read at the start of every session, so it has to stay short.
pub const BRAIN_CHARS: usize = 8000;
const VERSIONS_KEPT: i64 = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Brain {
    pub text: String,
    /// When it was written; 0 if never. Hand it back when saving, to notice a change in between.
    pub saved: i64,
    pub undo: i64,
    pub redo: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Forgotten {
    pub count: usize,
    /// False while another program still reads the old copy; the clean-up then follows by itself.
    pub wiped: bool,
}

/// Adds a note for the project of `store`, or for every project. Returns its number.
pub(crate) fn add_note(tx: &Connection, store: &Store, text: &str, everywhere: bool) -> Result<i64> {
    let project = if everywhere { GENERAL } else { &store.project };
    let cwd = if everywhere { String::new() } else { store.paths.project.to_string_lossy().into_owned() };
    let (owner, uuid) = (format!("notes:{project}"), uuid::Uuid::new_v4().to_string());
    let n = session_number(tx, &NewSession { id: &owner, project, cwd: &cwd, kind: Kind::Notes, parent: None })?;
    Ok(add_message(tx, n, NewMessage::new(&uuid, now(), Role::Note, text))?.unwrap_or_default())
}

pub(crate) fn tidy_text(text: &str) -> String {
    redact(text.replace("\r\n", "\n").replace('\0', "").trim())
}

fn read_brain(db: &Connection, session: &str) -> Result<(i64, Brain)> {
    let row = db
        .prepare_cached("SELECT id, ts FROM messages WHERE uuid=? AND size>0")?
        .query_row([format!("brain:{session}")], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
        .optional()?;
    let (undo, redo) = db
        .prepare_cached(
            "SELECT count(*) - coalesce(sum(redo),0), coalesce(sum(redo),0) FROM brain_history WHERE session=?",
        )?
        .query_row([session], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let (id, saved) = row.unwrap_or((0, 0));
    Ok((id, Brain { text: if id > 0 { body(db, id)? } else { String::new() }, saved, undo, redo }))
}

fn check_seen(seen: Option<i64>, brain: &Brain) -> Result<()> {
    match seen {
        Some(t) if t != brain.saved => {
            Err(refused("brain_changed", "This brain was changed in the meantime. Read it again before writing."))
        }
        _ => Ok(()),
    }
}

/// Puts `text` in place of the brain. The old text goes into the history, as something to undo or to redo.
fn replace(tx: &Connection, session: &str, old_id: i64, old: &Brain, text: &str, redo: bool) -> Result<()> {
    let owner = format!("brain:{session}");
    let home = if session == GENERAL {
        Some((GENERAL.to_owned(), String::new()))
    } else {
        tx.query_row("SELECT project, cwd FROM sessions WHERE id=? AND kind IN (1,2,5)", [session], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
    };
    let Some((project, cwd)) = home else {
        return Err(refused("no_session", format!("No such session in the archive: {session}")));
    };
    if old_id > 0 {
        tx.execute(
            "INSERT INTO brain_history(session, ts, text, redo) VALUES(?,?,?,?)",
            params![session, old.saved, old.text, redo],
        )?;
        remove(tx, &[old_id], false)?; // the text goes on in the history; merging the index is not worth it
    }
    if !text.is_empty() {
        let n = session_number(
            tx,
            &NewSession { id: &owner, project: &project, cwd: &cwd, kind: Kind::Brain, parent: None },
        )?;
        // Two writes in one millisecond must still be told apart.
        add_message(tx, n, NewMessage::new(&owner, now().max(old.saved + 1), Role::Brain, text))?;
    }
    tx.execute(
        "DELETE FROM brain_history WHERE session=?1 AND id <=
           (SELECT id FROM brain_history WHERE session=?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
        params![session, VERSIONS_KEPT],
    )?;
    Ok(())
}

impl Store {
    pub fn brain(&self, session: &str) -> Result<Brain> {
        Ok(read_brain(&self.db, session)?.1)
    }

    /// `seen`: the `saved` time the writer last read; refused when someone else wrote since.
    pub fn write_brain(&self, session: &str, text: &str, append: bool, seen: Option<i64>) -> Result<Brain> {
        self.write(|tx| {
            let (id, old) = read_brain(tx, session)?;
            check_seen(seen, &old)?;
            // Joined first: a secret can begin in the old part and end in the new one.
            let joined = if append && !old.text.is_empty() { format!("{}\n{text}", old.text) } else { text.to_owned() };
            let text = tidy_text(&joined);
            let size = text.chars().count();
            if size > BRAIN_CHARS {
                return Err(refused(
                    "brain_too_long",
                    format!(
                        "A brain holds at most {BRAIN_CHARS} characters; this has {size}. Shorten it and write again."
                    ),
                ));
            }
            if text != old.text {
                // What was undone stays reachable: from now on it is simply an older version.
                tx.execute("UPDATE brain_history SET redo=0 WHERE session=? AND redo=1", [session])?;
                replace(tx, session, id, &old, &text, false)?;
            }
            Ok(())
        })?;
        self.brain(session)
    }

    /// Goes back one version, or forward again with `redo`.
    pub fn step_brain(&self, session: &str, redo: bool, seen: Option<i64>) -> Result<Brain> {
        self.write(|tx| {
            let (id, old) = read_brain(tx, session)?;
            check_seen(seen, &old)?;
            let row: Option<(i64, String)> = tx
                .query_row(
                    "SELECT id, text FROM brain_history WHERE session=? AND redo=? ORDER BY id DESC LIMIT 1",
                    params![session, redo],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((version, text)) = row else {
                return Err(refused("no_version", "There is no other version to go to."));
            };
            tx.execute("DELETE FROM brain_history WHERE id=?", [version])?;
            replace(tx, session, id, &old, &text, !redo)
        })?;
        self.brain(session)
    }

    pub fn save_note(&self, title: &str, text: &str, everywhere: bool) -> Result<i64> {
        let text = tidy_text(&format!("{}\n{text}", title.trim()));
        if text.is_empty() {
            return Err(refused("empty_note", "The note is empty."));
        }
        self.write(|tx| add_note(tx, self, &text, everywhere))
    }

    pub fn edit_note(&self, id: i64, text: &str) -> Result<()> {
        let text = tidy_text(text);
        if text.is_empty() {
            return Err(refused("empty_note", "The note is empty. Delete it instead."));
        }
        self.write(|tx| {
            if !tx.prepare("SELECT 1 FROM messages WHERE id=? AND role=6 AND size>0")?.exists([id])? {
                return Err(refused("note_gone", "This note no longer exists."));
            }
            rewrite(tx, id, &text)
        })
    }

    pub(crate) fn forget(&self, work: impl FnOnce(&rusqlite::Transaction) -> Result<usize>) -> Result<Forgotten> {
        // The reminder to wipe is stored together with the work, so that a crash cannot lose it.
        let count = self.write(|tx| {
            let count = work(tx)?;
            tx.execute("INSERT OR REPLACE INTO settings VALUES('wipe', hex(randomblob(8)))", [])?;
            Ok(count)
        })?;
        // From here on nothing can go wrong for the user: whatever is left is finished in the background.
        let clean = self.tidy(std::time::Duration::from_secs(2)).is_ok_and(|more| !more);
        Ok(Forgotten { count, wiped: clean && self.finish_wipe().unwrap_or(false) })
    }

    /// Empties the log that still holds deleted text. Called again later when it does not succeed.
    pub fn finish_wipe(&self) -> Result<bool> {
        let Some(asked) = self.setting("wipe")? else { return Ok(true) };
        if !(self.scrub()? && self.empty_log()?) {
            return Ok(false);
        }
        // Only this request is done; another program may have made a new one meanwhile.
        self.write(|tx| Ok(tx.execute("DELETE FROM settings WHERE key='wipe' AND value=?", [&asked])?))?;
        Ok(true)
    }

    /// Stops or resumes archiving one chat. Resuming also brings in what was said meanwhile.
    pub fn skip_session(&self, session: &str, skip: bool) -> Result<()> {
        self.write(|tx| {
            // A chat can be kept out before anything of it was archived.
            let known = tx.prepare("SELECT 1 FROM sessions WHERE id=?")?.exists([session])?;
            if !known && uuid::Uuid::try_parse(session).is_err() {
                return Err(refused("no_session", format!("No such session in the archive: {session}")));
            }
            if skip {
                set_setting(tx, &format!("skip:{session}"), Some("1"))
            } else {
                crate::trash::resume(tx, session)
            }
        })
    }
}
