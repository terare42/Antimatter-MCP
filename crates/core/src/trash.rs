// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trash: what is deleted or shortened goes here first and can be put back until the trash is emptied.

use rusqlite::{Connection, OptionalExtension, params};

use crate::brain::Forgotten;
use crate::error::{Result, refused};
use crate::store::{
    NewMessage, Role, Store, add_message, erase, leave_index, pack, recount, set_setting, set_text, setting, unpack,
};
use crate::text::{head, now, one_line};

/// What a row of the trash is.
const MESSAGE: i64 = 0;
const VERSION: i64 = 1;
const TITLE: i64 = 2;
const TOUCHED: i64 = 3;
const LEDGER: i64 = 4;
const USAGE: i64 = 5;
const SERVED: i64 = 6;
const LINK: i64 = 7;
/// The chat was already kept from being archived before it was deleted.
pub(crate) const SKIPPED: i64 = 8;

/// Tool output longer than this can be shortened.
pub const LONG: i64 = 2_000;
/// What is left of it at the start and at the end.
const START: usize = 1_200;
const END: usize = 500;
/// Messages shortened at a time, so that other programs get their turn at writing.
const BATCH: usize = 500;

#[derive(Debug, serde::Serialize)]
pub struct Trashed {
    pub n: i64,
    pub ts: i64,
    /// `chat`, `message`, `note`, `brain` or `compressed`.
    pub kind: String,
    pub title: String,
    pub count: i64,
    pub chars: i64,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Restored {
    pub count: usize,
    /// Shortened messages that are deleted now. Their full text waits here until they are put back.
    pub left: i64,
}

/// What can be shortened.
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Room {
    pub count: i64,
    /// Characters that would leave the chats.
    pub chars: i64,
}

/// Which chats to shorten.
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    /// One chat with its subagents.
    Chat(&'a str),
    /// Every chat whose last message is at least this many days old.
    Older(i64),
}

fn open_entry(tx: &Connection, kind: &str, session: &str, title: &str) -> Result<i64> {
    tx.execute(
        "INSERT INTO trash(ts, kind, session, title, count, chars) VALUES(?,?,?,?,0,0)",
        params![now(), kind, session, title],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Copies messages into an entry. What belongs to them follows with [`keep_ties`].
fn keep(tx: &Connection, n: i64, ids: &[i64]) -> Result<()> {
    let mut copy = tx.prepare_cached(
        "INSERT INTO trash_rows(n, part, id, uuid, session, ts, role, size, text)
         SELECT ?1, 0, m.id, m.uuid, s.id, m.ts, m.role, m.size, b.text
         FROM messages m JOIN bodies b ON b.id=m.id JOIN sessions s ON s.n=m.session WHERE m.id=?2 AND m.size>0",
    )?;
    for id in ids {
        copy.execute([n, *id])?;
    }
    Ok(())
}

fn keep_ties(tx: &Connection, n: i64) -> Result<()> {
    let ours = "(SELECT id FROM trash_rows WHERE n=?1 AND part=0)";
    for (part, rest) in [
        (TOUCHED, "id, 0, 0, path FROM touched WHERE id IN"),
        (LEDGER, "id, kind, source, replaced FROM ledger WHERE id IN"),
        (LINK, "id, 0, source, '' FROM ledger WHERE source IN"),
        (LINK, "id, 1, replaced, '' FROM ledger WHERE replaced IN"),
    ] {
        tx.execute(
            &format!("INSERT INTO trash_rows(n, part, id, role, ts, text) SELECT ?1, {part}, {rest} {ours}"),
            [n],
        )?;
    }
    Ok(())
}

fn keep_versions(tx: &Connection, n: i64, session: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO trash_rows(n, part, session, ts, role, size, text)
         SELECT ?1, 1, session, ts, redo, length(text), text FROM brain_history WHERE session=?2 ORDER BY id",
        params![n, session],
    )?;
    Ok(())
}

/// Counts what the entries hold now and drops those that hold nothing.
pub(crate) fn settle(tx: &Connection) -> Result<()> {
    tx.execute_batch(
        "UPDATE trash SET (count, chars) =
           (SELECT coalesce(sum(part=0),0), coalesce(sum(size),0) FROM trash_rows r WHERE r.n=trash.n);
         DELETE FROM trash WHERE NOT EXISTS(SELECT 1 FROM trash_rows r WHERE r.n=trash.n AND r.part<=3);
         DELETE FROM trash_rows WHERE n NOT IN (SELECT n FROM trash);",
    )?;
    Ok(())
}

/// Deletes one message, note or brain; a brain with its older versions.
fn drop_message(tx: &Connection, id: i64) -> Result<usize> {
    let session = brain_of(tx, id)?;
    if let Some(session) = &session {
        tx.execute("DELETE FROM brain_history WHERE session=?", [session])?;
    }
    // The error it tells of was also kept for the warning before a command.
    let text = one_line(&crate::store::body(tx, id)?);
    let failures: Vec<(i64, String)> = tx
        .prepare("SELECT key, error FROM failures")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (key, error) in failures {
        if text.contains(&one_line(&error)) {
            tx.execute("DELETE FROM failures WHERE key=?", [key])?;
        }
    }
    erase(tx, &[id], session.is_none())
}

/// The chat whose brain this message is.
fn brain_of(tx: &Connection, id: i64) -> Result<Option<String>> {
    let uuid: Option<String> =
        tx.query_row("SELECT uuid FROM messages WHERE id=? AND role=7", [id], |r| r.get(0)).optional()?;
    Ok(uuid.as_deref().and_then(|u| u.strip_prefix("brain:")).map(str::to_owned))
}

fn ids(tx: &Connection, sql: &str, key: &str) -> Result<Vec<i64>> {
    Ok(tx.prepare(sql)?.query_map([key], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

/// The messages of a chat and its subagents, and its brain.
fn chat_ids(tx: &Connection, session: &str) -> Result<(Vec<i64>, Vec<i64>)> {
    let known = tx.prepare("SELECT 1 FROM sessions WHERE id=? AND kind IN (1,2,5)")?.exists([session])?;
    if !known {
        return Err(refused("no_session", format!("No such session in the archive: {session}")));
    }
    let own =
        "SELECT m.id FROM sessions s JOIN messages m ON m.session=s.n WHERE (s.id=?1 OR s.parent=?1) AND m.size>0";
    let of_brain = "SELECT m.id FROM sessions s JOIN messages m ON m.session=s.n WHERE s.id=? AND m.size>0";
    Ok((ids(tx, own, session)?, ids(tx, of_brain, &format!("brain:{session}"))?))
}

/// Deletes a chat with its subagents, title and brain, and keeps it from being archived again.
fn drop_chat(tx: &Connection, session: &str, own: &[i64], brain: &[i64]) -> Result<usize> {
    set_setting(tx, &format!("skip:{session}"), Some("1"))?;
    for table in ["brain_history", "titles", "usage", "served", "failures"] {
        tx.execute(&format!("DELETE FROM {table} WHERE session=?"), [session])?;
    }
    Ok(erase(tx, own, true)? + erase(tx, brain, false)?)
}

fn no_entry(n: i64) -> crate::error::Error {
    refused("no_trash", format!("The trash has no entry {n}."))
}

impl Store {
    /// Moves one message, note or brain to the trash.
    pub fn trash_message(&self, id: i64) -> Result<Forgotten> {
        self.forget(|tx| {
            let role: Option<i64> =
                tx.query_row("SELECT role FROM messages WHERE id=? AND size>0", [id], |r| r.get(0)).optional()?;
            let Some(role) = role else { return Ok(0) };
            let kind = match role {
                6 => "note",
                7 => "brain",
                _ => "message",
            };
            let title = one_line(head(&crate::store::body(tx, id)?, 90));
            let n = open_entry(tx, kind, "", &title)?;
            keep(tx, n, &[id])?;
            keep_ties(tx, n)?;
            if let Some(session) = brain_of(tx, id)? {
                keep_versions(tx, n, &session)?;
            }
            settle(tx)?;
            drop_message(tx, id)
        })
    }

    /// Moves a chat to the trash with its subagents, title and brain. It is not archived again unless
    /// it is put back.
    pub fn trash_session(&self, session: &str) -> Result<Forgotten> {
        self.forget(|tx| {
            let (own, brain) = chat_ids(tx, session)?;
            let n = open_entry(tx, "chat", session, &chat_title(tx, session)?)?;
            keep(tx, n, &own)?;
            keep(tx, n, &brain)?;
            keep_ties(tx, n)?;
            keep_versions(tx, n, session)?;
            let key = params![n, session];
            tx.execute(
                "INSERT INTO trash_rows(n, part, session, text) SELECT ?, 2, session, title FROM titles WHERE session=?",
                key,
            )?;
            tx.execute(
                "INSERT INTO trash_rows(n, part, text) SELECT ?, 5,
                   json_array(id, session, ts, model, input, output, written, read) FROM usage WHERE session=?",
                key,
            )?;
            tx.execute(
                "INSERT INTO trash_rows(n, part, text) SELECT ?, 6,
                   json_array(day, session, given, whole, times) FROM served WHERE session=?",
                key,
            )?;
            if setting(tx, &format!("skip:{session}"))?.is_some() {
                tx.execute("INSERT INTO trash_rows(n, part) VALUES(?,?)", [n, SKIPPED])?;
            }
            settle(tx)?;
            drop_chat(tx, session, &own, &brain)
        })
    }

    /// Deletes one message, note or brain for good, also from the trash.
    pub fn forget_message(&self, id: i64) -> Result<Forgotten> {
        self.forget(|tx| {
            if let Some(session) = brain_of(tx, id)? {
                tx.execute("DELETE FROM trash_rows WHERE part=1 AND session=?", [session])?;
            }
            let gone = drop_message(tx, id)?;
            let kept = tx.execute("DELETE FROM trash_rows WHERE part=0 AND id=?", [id])?;
            settle(tx)?;
            Ok(gone.max(kept))
        })
    }

    /// Deletes a chat for good, also from the trash.
    pub fn forget_session(&self, session: &str) -> Result<Forgotten> {
        self.forget(|tx| {
            let (own, brain) = chat_ids(tx, session)?;
            let gone = drop_chat(tx, session, &own, &brain)?;
            let kept = tx.execute(
                "DELETE FROM trash_rows WHERE part=0 AND
                   session IN (SELECT id FROM sessions WHERE id=?1 OR parent=?1 OR id='brain:'||?1)",
                [session],
            )?;
            tx.execute("DELETE FROM trash_rows WHERE part IN (1,2) AND session=?", [session])?;
            tx.execute(
                "DELETE FROM trash_rows WHERE n IN (SELECT n FROM trash WHERE kind='chat' AND session=?)",
                [session],
            )?;
            settle(tx)?;
            Ok(gone.max(kept))
        })
    }

    /// What is in the trash, the newest first.
    pub fn trash(&self, limit: usize) -> Result<Vec<Trashed>> {
        let mut rows = self.db.prepare("SELECT n, ts, kind, title, count, chars FROM trash ORDER BY n DESC LIMIT ?")?;
        let rows = rows.query_map([limit as i64], |r| {
            Ok(Trashed {
                n: r.get(0)?,
                ts: r.get(1)?,
                kind: r.get(2)?,
                title: r.get(3)?,
                count: r.get(4)?,
                chars: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Puts an entry of the trash back where it was.
    pub fn restore(&self, n: i64) -> Result<Restored> {
        self.write(|tx| {
            let entry: Option<(String, String)> = tx
                .query_row("SELECT kind, session FROM trash WHERE n=?", [n], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((kind, session)) = entry else { return Err(no_entry(n)) };
            // Older versions first: a brain that finds a newer one in its place becomes the last of them.
            tx.execute(
                "INSERT INTO brain_history(session, ts, text, redo)
                 SELECT session, ts, text, role AND NOT EXISTS(
                   SELECT 1 FROM messages m WHERE m.uuid='brain:'||trash_rows.session AND m.size>0)
                 FROM trash_rows WHERE n=? AND part=? ORDER BY k",
                [n, VERSION],
            )?;
            let mut back = Vec::new();
            let mut count = 0;
            let keys: Vec<i64> = tx
                .prepare("SELECT k FROM trash_rows WHERE n=? AND part=0 ORDER BY k")?
                .query_map([n], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for k in keys {
                let Some(id) = put_back(tx, k, kind == "compressed")? else { continue };
                back.push(id);
                count += 1;
                tx.execute("DELETE FROM trash_rows WHERE k=?", [k])?;
            }
            leave_index(tx, &back)?;
            put_ties_back(tx, n)?;
            let mut sessions: Vec<i64> = Vec::new();
            for id in &back {
                let session = tx.query_row("SELECT session FROM messages WHERE id=?", [id], |r| r.get(0))?;
                if !sessions.contains(&session) {
                    sessions.push(session);
                }
            }
            for session in sessions {
                recount(tx, session)?;
            }
            let was_skipped = tx.prepare("SELECT 1 FROM trash_rows WHERE n=? AND part=?")?.exists([n, SKIPPED])?;
            if kind == "chat" && !was_skipped {
                resume(tx, &session)?;
            }
            tx.execute("DELETE FROM trash_rows WHERE n=? AND part<>?", [n, MESSAGE])?;
            settle(tx)?;
            let left = tx.query_row("SELECT count(*) FROM trash_rows WHERE n=?", [n], |r| r.get(0))?;
            Ok(Restored { count, left })
        })
    }

    /// Deletes one entry of the trash, or all of it, for good.
    pub fn empty_trash(&self, n: Option<i64>) -> Result<Forgotten> {
        self.forget(|tx| {
            let count = match n {
                Some(n) => {
                    tx.execute("DELETE FROM trash_rows WHERE n=?", [n])?;
                    let gone = tx.execute("DELETE FROM trash WHERE n=?", [n])?;
                    if gone == 0 {
                        return Err(no_entry(n));
                    }
                    gone
                }
                None => {
                    tx.execute("DELETE FROM trash_rows", [])?;
                    tx.execute("DELETE FROM trash", [])?
                }
            };
            shrink_later(tx)?;
            Ok(count)
        })
    }

    fn long_ids(&self, scope: Scope<'_>) -> Result<Vec<(i64, i64)>> {
        let (which, key) = match scope {
            Scope::Chat(session) => {
                if !self.db.prepare("SELECT 1 FROM sessions WHERE id=? AND kind IN (1,2,5)")?.exists([session])? {
                    return Err(refused("no_session", format!("No such session in the archive: {session}")));
                }
                ("s.id=?1 OR s.parent=?1", rusqlite::types::Value::from(session.to_owned()))
            }
            Scope::Older(days) => {
                let before = now() - days.max(0).saturating_mul(86_400_000);
                ("s.kind IN (1,2,5) AND s.last_ts<=?1", before.into())
            }
        };
        let sql = format!(
            "SELECT m.id, m.size FROM sessions s JOIN messages m ON m.session=s.n
             WHERE ({which}) AND m.role=3 AND m.size>{LONG}"
        );
        let mut rows = self.db.prepare(&sql)?;
        let rows = rows.query_map([key], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Counts what [`Store::compress`] would shorten. Changes nothing.
    pub fn compressible(&self, scope: Scope<'_>) -> Result<Room> {
        let long = self.long_ids(scope)?;
        let kept = (START + END) as i64;
        Ok(Room { count: long.len() as i64, chars: long.iter().map(|(_, size)| size - kept).sum() })
    }

    /// Shortens long tool output to its start and end. What people and models said stays whole. The full
    /// text goes to the trash, so this can be undone until the trash is emptied.
    pub fn compress(&self, scope: Scope<'_>) -> Result<Room> {
        let long = self.long_ids(scope)?;
        let mut room = Room::default();
        let mut entry = None;
        for batch in long.chunks(BATCH) {
            self.write(|tx| {
                let n = match entry {
                    // Someone may have emptied the trash between two batches.
                    Some(n) if tx.prepare("SELECT 1 FROM trash WHERE n=?")?.exists([n])? => n,
                    _ => {
                        let (session, title) = match scope {
                            Scope::Chat(session) => (session, chat_title(tx, session)?),
                            Scope::Older(_) => ("", String::new()),
                        };
                        *entry.insert(open_entry(tx, "compressed", session, &title)?)
                    }
                };
                let mut done = Vec::new();
                let mut sessions: Vec<i64> = Vec::new();
                for &(id, _) in batch {
                    let now: Option<(i64, i64)> = tx
                        .prepare_cached("SELECT size, session FROM messages WHERE id=?")?
                        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?;
                    let Some((size, session)) = now.filter(|(size, _)| *size > LONG) else { continue };
                    keep(tx, n, &[id])?;
                    let short = shorten(&crate::store::body(tx, id)?, n);
                    room.chars += size - short.chars().count() as i64;
                    set_text(tx, id, &short)?;
                    done.push(id);
                    if !sessions.contains(&session) {
                        sessions.push(session);
                    }
                }
                room.count += done.len() as i64;
                leave_index(tx, &done)?;
                for session in sessions {
                    recount(tx, session)?;
                }
                settle(tx)
            })?;
        }
        Ok(room)
    }
}

fn chat_title(tx: &Connection, session: &str) -> Result<String> {
    let title: Option<String> = tx.query_row(
        "SELECT coalesce((SELECT title FROM titles WHERE session=?1), (SELECT asked FROM sessions WHERE id=?1))",
        [session],
        |r| r.get(0),
    )?;
    Ok(one_line(head(&title.unwrap_or_default(), 90)))
}

fn shorten(text: &str, n: i64) -> String {
    let size = text.chars().count();
    let cut = |at: usize| text.char_indices().nth(at).map_or(text.len(), |(i, _)| i);
    let (start, end) = (cut(START), cut(size.saturating_sub(END)));
    let gone = size.saturating_sub(START + END);
    format!(
        "{}\n[... {gone} characters shortened by Antimatter; the full text is entry {n} of its trash ...]\n{}",
        &text[..start],
        &text[end..]
    )
}

/// Archives a chat again, from the beginning of its files; what is there already is passed over.
pub(crate) fn resume(tx: &Connection, session: &str) -> Result<()> {
    set_setting(tx, &format!("skip:{session}"), None)?;
    tx.execute("DELETE FROM files WHERE instr(path, ?)>0", [session])?;
    tx.execute("DELETE FROM usage_files WHERE instr(path, ?)>0", [session])?;
    Ok(())
}

/// Has the file written anew when a good part of it is empty, so that the space goes back to the disk.
fn shrink_later(tx: &Connection) -> Result<()> {
    let page = |name: &str| tx.query_row(&format!("PRAGMA {name}"), [], |r| r.get::<_, i64>(0));
    if page("freelist_count")? * 5 > page("page_count")? {
        set_setting(tx, crate::store::SCRUBBED, None)?;
    }
    Ok(())
}

/// Puts one message back. `None` when it has to wait because the message it belongs to is deleted.
fn put_back(tx: &Connection, k: i64, compressed: bool) -> Result<Option<i64>> {
    let (id, uuid, session, ts, role, text) =
        tx.query_row("SELECT id, uuid, session, ts, role, text FROM trash_rows WHERE k=?", [k], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                Role::from_code(r.get(4)?),
                unpack(r.get_ref(5)?)?,
            ))
        })?;
    let there: Option<(i64, i64)> = tx
        .query_row("SELECT id, size FROM messages WHERE uuid=?", [&uuid], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match there {
        Some((_, 0)) if compressed => Ok(None),
        Some((_, 0)) => {
            tx.execute("INSERT OR REPLACE INTO bodies VALUES(?,?)", params![id, pack("")])?;
            set_text(tx, id, &text)?;
            Ok(Some(id))
        }
        Some((now_id, _)) if compressed => {
            set_text(tx, now_id, &text)?;
            Ok(Some(now_id))
        }
        Some((now_id, _)) => {
            // A brain written since stays; the old one can be reached by undoing.
            if let Some(owner) = uuid.strip_prefix("brain:").filter(|_| role == Role::Brain) {
                tx.execute(
                    "INSERT INTO brain_history(session, ts, text, redo) VALUES(?,?,?,0)",
                    params![owner, ts, text],
                )?;
            }
            Ok(Some(now_id))
        }
        None if compressed => Ok(None),
        None => {
            let owner = tx.query_row("SELECT n FROM sessions WHERE id=?", [&session], |r| r.get(0))?;
            add_message(tx, owner, NewMessage::new(&uuid, ts, role, &text))
        }
    }
}

fn put_ties_back(tx: &Connection, n: i64) -> Result<()> {
    let from = "FROM trash_rows r WHERE r.n=?1 AND r.part=";
    let field = |i: usize| format!("json_extract(r.text, '$[{i}]')");
    let fields = |count: usize| (0..count).map(field).collect::<Vec<_>>().join(", ");
    for (part, sql) in [
        (TITLE, "INSERT OR IGNORE INTO titles SELECT r.session, r.text ".to_owned()),
        (LEDGER, "INSERT OR IGNORE INTO ledger SELECT r.id, r.role, r.ts, CAST(r.text AS INTEGER) ".to_owned()),
        (USAGE, format!("INSERT OR IGNORE INTO usage SELECT {} ", fields(8))),
        (SERVED, format!("INSERT OR IGNORE INTO served SELECT {} ", fields(5))),
    ] {
        tx.execute(&format!("{sql}{from}{part}"), [n])?;
    }
    tx.execute(
        &format!(
            "INSERT OR IGNORE INTO touched SELECT m.session, r.text, r.id FROM trash_rows r
             JOIN messages m ON m.id=r.id WHERE r.n=?1 AND r.part={TOUCHED}"
        ),
        [n],
    )?;
    for (role, column) in [(0, "source"), (1, "replaced")] {
        tx.execute(
            &format!(
                "UPDATE ledger SET {column}=l.ts FROM trash_rows l
                 WHERE l.n=?1 AND l.part={LINK} AND l.role={role} AND l.id=ledger.id AND ledger.{column}=0"
            ),
            [n],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_error_of_a_deleted_message_is_not_told_again() {
        let (_dir, store) = crate::private::tests::world();
        store.note_failure("one", "p", "", "make", "Exit code 2\nno walrus at the harbour").unwrap();
        store.note_failure("one", "p", "", "test", "Exit code 2\nsomething else").unwrap();
        store.save_note("", "Exit code 2\nno walrus at the harbour", false).unwrap();
        let id: i64 = store.db.query_row("SELECT max(id) FROM messages", [], |r| r.get(0)).unwrap();
        store.trash_message(id).unwrap();
        let left: Vec<String> = {
            let mut all = store.db.prepare("SELECT error FROM failures").unwrap();
            all.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(left, ["Exit code 2\nsomething else"]);
    }
}
