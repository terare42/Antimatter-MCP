// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The database: schema, connections and the only functions that add or take out messages.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::error::{Error, Result, refused};
use crate::paths::{Paths, project_key};
use crate::search::watch_time;
use crate::spelling::words_of;
use crate::text::{fold, head};

pub(crate) const SCHEMA_VERSION: i64 = 1;
/// Characters per search index. A shard small enough to be searched by one thread in a moment,
/// and to be cleaned after a deletion without touching the rest.
const SHARD_CHARS: i64 = if cfg!(test) { 3_000 } else { 400_000_000 };
/// The setting that counts how often the list of words was thrown away.
const WORDS_ROUND: &str = "words_round";
/// Shorter bodies are stored as they are; packing would not pay.
const PACK_FROM: usize = 400;
/// First words of the sessions Claude Code opens by itself to describe another session.
pub(crate) const AUTOMATED: &str = "Below is a conversation log from a Claude Code";
/// The "session" of the brain all chats share.
pub const GENERAL: &str = "*";

/// Set once no page of the file can still hold text deleted before `secure_delete` was always on.
pub(crate) const SCRUBBED: &str = "scrubbed";

const SCHEMA: &str = "
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE files(path TEXT PRIMARY KEY, offset INTEGER NOT NULL, tail INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE sessions(
  n INTEGER PRIMARY KEY, id TEXT UNIQUE NOT NULL, project TEXT NOT NULL, cwd TEXT NOT NULL,
  kind INTEGER NOT NULL, parent TEXT, asked TEXT,
  first_ts INTEGER NOT NULL DEFAULT 0, last_ts INTEGER NOT NULL DEFAULT 0,
  first_id INTEGER NOT NULL DEFAULT 0, last_id INTEGER NOT NULL DEFAULT 0, live_id INTEGER NOT NULL DEFAULT 0,
  count INTEGER NOT NULL DEFAULT 0, chars INTEGER NOT NULL DEFAULT 0, folds INTEGER NOT NULL DEFAULT 0);
CREATE INDEX sessions_recent ON sessions(kind, last_ts);
CREATE INDEX sessions_parent ON sessions(parent) WHERE parent IS NOT NULL;
CREATE TABLE titles(session TEXT PRIMARY KEY, title TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE messages(
  id INTEGER PRIMARY KEY, uuid TEXT UNIQUE NOT NULL, session INTEGER NOT NULL,
  ts INTEGER NOT NULL, role INTEGER NOT NULL, size INTEGER NOT NULL);
CREATE INDEX messages_session ON messages(session, id);
CREATE INDEX messages_notes ON messages(role, id) WHERE role >= 6;
CREATE TABLE bodies(id INTEGER PRIMARY KEY, text NOT NULL);
CREATE TABLE touched(session INTEGER NOT NULL, path TEXT NOT NULL, id INTEGER NOT NULL, PRIMARY KEY(session, path)) WITHOUT ROWID;
CREATE TABLE recalled(session TEXT NOT NULL, id INTEGER NOT NULL, PRIMARY KEY(session, id)) WITHOUT ROWID;
CREATE TABLE brain_history(id INTEGER PRIMARY KEY, session TEXT NOT NULL, ts INTEGER NOT NULL, text TEXT NOT NULL, redo INTEGER NOT NULL DEFAULT 0);
CREATE INDEX brain_history_session ON brain_history(session, id);
CREATE TABLE shards(n INTEGER PRIMARY KEY, first_id INTEGER NOT NULL, chars INTEGER NOT NULL, tidy INTEGER NOT NULL);
CREATE TABLE catalog(
  id INTEGER PRIMARY KEY, key TEXT UNIQUE NOT NULL, scope TEXT NOT NULL, stamp INTEGER NOT NULL,
  kind TEXT NOT NULL, name TEXT NOT NULL, about TEXT NOT NULL, text TEXT NOT NULL);
CREATE VIRTUAL TABLE catalog_fts USING fts5(name, body, content='', contentless_delete=1);
";

/// Came later than the first archives. Older versions can still work with an archive that has it.
/// `words` has the words of the indexes in `listed` that can be the right spelling of another.
const LATER: &str = "
CREATE INDEX messages_tools ON messages(role) WHERE role = 3;
CREATE INDEX sessions_project ON sessions(project, first_id, last_id, count) WHERE count > 0;
CREATE TABLE listed(n INTEGER PRIMARY KEY);
CREATE TABLE words(word TEXT PRIMARY KEY) WITHOUT ROWID;
";

/// Came later still. `usage` has the tokens of every answer; `usage_files` is how far its reader got.
/// `ledger` marks notes as lessons (1) or decisions (2), with the message a decision came from and the
/// one that took its place. `served` is how much the memory gave, and how long the chats behind it are.
const LATEST: &str = "
CREATE TABLE usage(id TEXT PRIMARY KEY, session TEXT NOT NULL, ts INTEGER NOT NULL, model TEXT NOT NULL,
  input INTEGER NOT NULL, output INTEGER NOT NULL, written INTEGER NOT NULL, read INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX usage_ts ON usage(ts, session);
CREATE TABLE usage_files(path TEXT PRIMARY KEY, offset INTEGER NOT NULL, tail INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE ledger(id INTEGER PRIMARY KEY, kind INTEGER NOT NULL,
  source INTEGER NOT NULL DEFAULT 0, replaced INTEGER NOT NULL DEFAULT 0);
CREATE TABLE served(day INTEGER NOT NULL, session TEXT NOT NULL, given INTEGER NOT NULL, whole INTEGER NOT NULL,
  times INTEGER NOT NULL, PRIMARY KEY(day, session)) WITHOUT ROWID;
";

/// The trash: one row per deletion and, in `trash_rows`, what it took. See `trash.rs`.
const TRASH: &str = "
CREATE TABLE trash(n INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, kind TEXT NOT NULL,
  session TEXT NOT NULL, title TEXT NOT NULL, count INTEGER NOT NULL, chars INTEGER NOT NULL);
CREATE TABLE trash_rows(k INTEGER PRIMARY KEY, n INTEGER NOT NULL, part INTEGER NOT NULL,
  id INTEGER NOT NULL DEFAULT 0, uuid TEXT NOT NULL DEFAULT '', session TEXT NOT NULL DEFAULT '',
  ts INTEGER NOT NULL DEFAULT 0, role INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL DEFAULT 0, text);
CREATE INDEX trash_rows_entry ON trash_rows(n, part, id);
CREATE INDEX trash_rows_id ON trash_rows(id) WHERE part = 0;
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum Role {
    User = 1,
    Assistant = 2,
    Tool = 3,
    Summary = 4,
    Agent = 5,
    Note = 6,
    Brain = 7,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
            Role::Summary => "summary",
            Role::Agent => "agent",
            Role::Note => "note",
            Role::Brain => "brain",
        }
    }

    pub(crate) fn from_code(code: i64) -> Self {
        [Role::User, Role::Assistant, Role::Tool, Role::Summary, Role::Agent, Role::Note, Role::Brain]
            .into_iter()
            .find(|r| *r as i64 == code)
            .unwrap_or(Role::Tool)
    }

    pub(crate) fn from_name(name: &str) -> Self {
        (1..=7).map(Role::from_code).find(|r| r.name() == name).unwrap_or(Role::Tool)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum Kind {
    Chat = 1,
    Agent = 2,
    Notes = 3,
    Brain = 4,
    /// Opened by Claude Code itself; not something the user talked in.
    Automated = 5,
}

pub(crate) struct NewSession<'a> {
    pub id: &'a str,
    pub project: &'a str,
    pub cwd: &'a str,
    pub kind: Kind,
    pub parent: Option<&'a str>,
}

pub(crate) struct NewMessage<'a> {
    /// Kept as given when old archives are taken over, because brains and notes cite the numbers.
    pub id: Option<i64>,
    pub uuid: &'a str,
    pub ts: i64,
    pub role: Role,
    pub text: &'a str,
    pub packed: Option<Value>,
    pub folded: Option<&'a str>,
}

impl<'a> NewMessage<'a> {
    pub fn new(uuid: &'a str, ts: i64, role: Role, text: &'a str) -> Self {
        NewMessage { id: None, uuid, ts, role, text, packed: None, folded: None }
    }
}

pub struct Store {
    pub paths: Paths,
    pub(crate) db: Connection,
    /// The key of the project this process works for.
    pub(crate) project: String,
    /// Idle connections for searching several indexes at once.
    pub(crate) pool: Mutex<Vec<Connection>>,
}

pub(crate) fn is_busy(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
    matches!(e.sqlite_error_code(), Some(DatabaseBusy | DatabaseLocked))
}

#[cfg(unix)]
fn owner_only(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

/// On Windows the user's own folder is already closed to other users.
#[cfg(not(unix))]
fn owner_only(_: &Path, _: u32) -> std::io::Result<()> {
    Ok(())
}

fn tune(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "PRAGMA synchronous=NORMAL; PRAGMA mmap_size=8589934592; PRAGMA cache_size=-32000; PRAGMA temp_store=MEMORY;
         PRAGMA secure_delete=ON;",
    )?;
    db.set_prepared_statement_cache_capacity(64);
    Ok(())
}

fn prepare(paths: &Paths, patience: Duration) -> Result<Connection> {
    let file = paths.database();
    fs::create_dir_all(&paths.home)?;
    owner_only(&paths.home, 0o700)?;
    let mut db = Connection::open(&file)?;
    watch_time(&mut db)?;
    db.busy_timeout(patience)?;
    let mode: String = db.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    if mode != "wal" {
        db.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
        owner_only(&file, 0o600)?;
    }
    tune(&db)?;
    let version = |db: &Connection| db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0));
    if version(&db)? == 0 {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if version(&tx)? == 0 {
            tx.execute_batch(SCHEMA)?;
            add_shard(&tx, 1, 0)?;
            set_setting(&tx, SCRUBBED, Some("1"))?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        tx.commit()?;
    }
    if version(&db)? > SCHEMA_VERSION {
        return Err(refused(
            "newer_archive",
            "This archive was written by a newer version of Antimatter. Update Antimatter.",
        ));
    }
    add_later_tables(&mut db)?;
    Ok(db)
}

/// Commands that failed, what the user has dealt with, and what added tools looked like.
const NEWER: &str = "
CREATE TABLE failures(key INTEGER PRIMARY KEY, session TEXT NOT NULL, error TEXT NOT NULL,
    failed INTEGER NOT NULL, tried INTEGER NOT NULL, times INTEGER NOT NULL);
CREATE TABLE settled(kind INTEGER NOT NULL, key INTEGER NOT NULL, PRIMARY KEY(kind, key)) WITHOUT ROWID;
CREATE TABLE fingerprints(key TEXT PRIMARY KEY, hash TEXT NOT NULL, ts INTEGER NOT NULL) WITHOUT ROWID;
";

/// Brings an archive from an earlier version up to date.
pub(crate) fn add_later_tables(db: &mut Connection) -> Result<()> {
    for (last_table, sql) in [("words", LATER), ("served", LATEST), ("trash_rows", TRASH), ("fingerprints", NEWER)] {
        let complete = |db: &Connection| db.prepare("SELECT 1 FROM sqlite_master WHERE name=?")?.exists([last_table]);
        if !complete(db)? {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if !complete(&tx)? {
                tx.execute_batch(sql)?;
            }
            tx.commit()?;
        }
    }
    Ok(())
}

pub(crate) fn add_shard(db: &Connection, n: i64, first_id: i64) -> rusqlite::Result<()> {
    db.execute_batch(&format!("CREATE VIRTUAL TABLE fts_{n} USING fts5(body, content='', contentless_delete=1)"))?;
    db.execute("INSERT INTO shards VALUES(?,?,0,0)", [n, first_id])?;
    Ok(())
}

/// A read-only connection that searches beside the main one.
pub(crate) fn reader(paths: &Paths) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut db = Connection::open_with_flags(paths.database(), flags)?;
    watch_time(&mut db)?;
    db.busy_timeout(Duration::from_secs(2))?;
    tune(&db)?;
    Ok(db)
}

impl Store {
    /// `patience`: how long a statement waits for another process that is writing.
    pub fn open(paths: Paths, patience: Duration) -> Result<Self> {
        let start = Instant::now();
        loop {
            // Switching a new database to WAL fails at once, without waiting, when several start together.
            match prepare(&paths, patience) {
                Err(Error::Sql(e)) if is_busy(&e) && start.elapsed() < patience => {
                    std::thread::sleep(Duration::from_millis(40));
                }
                Err(e) => return Err(e),
                Ok(db) => {
                    let project = project_key(&paths.project);
                    return Ok(Store { paths, db, project, pool: Mutex::default() });
                }
            }
        }
    }

    pub(crate) fn write<T>(&self, work: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let tx = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let out = work(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        setting(&self.db, key)
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        self.write(|tx| set_setting(tx, key, value))
    }

    /// Sorts one search index a little further. Returns whether there is more to do.
    ///
    /// Indexes that are full or had something deleted are merged into one piece, in short steps so
    /// that nobody waits; this is also what finally takes deleted words out of the file.
    pub fn tidy(&self, budget: Duration) -> Result<bool> {
        let start = Instant::now();
        loop {
            let next: Option<(i64, i64)> = self
                .db
                .query_row("SELECT n, tidy FROM shards WHERE tidy>0 ORDER BY n LIMIT 1", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            let Some((n, stage)) = next else {
                return Ok(false);
            };
            if start.elapsed() >= budget {
                return Ok(true);
            }
            self.write(|tx| {
                let before = tx.total_changes();
                // A negative count starts a full merge, positive ones carry it on.
                let pages = if stage == 1 { -400 } else { 400 };
                tx.execute(&format!("INSERT INTO fts_{n}(fts_{n}, rank) VALUES('merge', ?)"), [pages])?;
                let done = stage > 1 && tx.total_changes() - before < 2;
                tx.execute("UPDATE shards SET tidy=? WHERE n=?", [if done { 0 } else { 2 }, n])?;
                Ok(())
            })?;
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Adds the words of full indexes to the one list that other spellings are looked up in. Returns whether
    /// there is more to do.
    pub fn list_words(&self, budget: Duration) -> Result<bool> {
        let start = Instant::now();
        let last: i64 = self.db.query_row("SELECT max(n) FROM shards", [], |r| r.get(0))?;
        loop {
            // The last index is still being written; one that is not tidy may have deleted words.
            let next: Option<i64> = self
                .db
                .query_row(
                    "SELECT n FROM shards WHERE n<? AND tidy=0 AND n NOT IN (SELECT n FROM listed) ORDER BY n LIMIT 1",
                    [last],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(n) = next else {
                return Ok(false);
            };
            if start.elapsed() >= budget {
                return Ok(true);
            }
            let round = self.setting(WORDS_ROUND)?;
            let words = words_of(&self.db, &format!("fts_{n}"))?;
            self.write(|tx| {
                // Something was deleted while the words were read: they are read again.
                if setting(tx, WORDS_ROUND)? != round {
                    return Ok(());
                }
                let mut add = tx.prepare_cached("INSERT OR IGNORE INTO words VALUES(?)")?;
                for word in &words {
                    add.execute([word])?;
                }
                tx.execute("INSERT OR IGNORE INTO listed VALUES(?)", [n])?;
                Ok(())
            })?;
        }
    }

    /// Writes an archive from an earlier version anew, once: text it deleted can still stand in the gaps of
    /// the file. False when another process was using it.
    pub(crate) fn scrub(&self) -> Result<bool> {
        if self.setting(SCRUBBED)?.is_some() {
            return Ok(true);
        }
        self.db.pragma_update(None, "temp_store", "FILE")?; // the copy can be larger than the memory
        let done = self.db.execute_batch("VACUUM");
        self.db.pragma_update(None, "temp_store", "MEMORY")?;
        match done {
            Ok(()) => self.set_setting(SCRUBBED, Some("1")).map(|()| true),
            Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// Empties the write-ahead log, which still holds what was overwritten.
    /// False when another process was reading and it could not be emptied yet.
    pub(crate) fn empty_log(&self) -> Result<bool> {
        let busy: i64 = self.db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        Ok(busy == 0)
    }

    pub fn text_of(&self, id: i64) -> Result<String> {
        body(&self.db, id)
    }
}

pub(crate) fn setting(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db.prepare_cached("SELECT value FROM settings WHERE key=?")?.query_row([key], |r| r.get(0)).optional()?)
}

pub(crate) fn set_setting(db: &Connection, key: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(v) => db.execute(
            "INSERT INTO settings VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key, v],
        )?,
        None => db.execute("DELETE FROM settings WHERE key=?", [key])?,
    };
    Ok(())
}

pub(crate) fn pack(text: &str) -> Value {
    if text.len() >= PACK_FROM
        && let Ok(packed) = zstd::bulk::compress(text.as_bytes(), 3)
        && packed.len() < text.len()
    {
        return Value::Blob(packed);
    }
    Value::Text(text.to_owned())
}

pub(crate) fn unpack(value: ValueRef<'_>) -> rusqlite::Result<String> {
    match value {
        ValueRef::Blob(b) => zstd::stream::decode_all(b)
            .map(|v| String::from_utf8_lossy(&v).into_owned())
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Blob, Box::new(e))),
        other => Ok(String::from_utf8_lossy(other.as_bytes()?).into_owned()),
    }
}

/// The text of a message; empty when it was deleted.
pub(crate) fn body(db: &Connection, id: i64) -> Result<String> {
    let found = db
        .prepare_cached("SELECT text FROM bodies WHERE id=?")?
        .query_row([id], |r| unpack(r.get_ref(0)?))
        .optional()?;
    Ok(found.unwrap_or_default())
}

pub(crate) fn session_number(tx: &Connection, new: &NewSession) -> Result<i64> {
    let find = |tx: &Connection| {
        tx.prepare_cached("SELECT n FROM sessions WHERE id=?")?.query_row([new.id], |r| r.get(0)).optional()
    };
    if let Some(n) = find(tx)? {
        return Ok(n);
    }
    tx.prepare_cached("INSERT INTO sessions(id, project, cwd, kind, parent) VALUES(?,?,?,?,?)")?.execute(params![
        new.id,
        new.project,
        new.cwd,
        new.kind as i64,
        new.parent
    ])?;
    Ok(tx.last_insert_rowid())
}

/// The index new messages go into. Opens the next one when the present one is full.
fn open_shard(tx: &Connection, next_id: i64) -> Result<i64> {
    let (n, chars): (i64, i64) = tx
        .prepare_cached("SELECT n, chars FROM shards ORDER BY n DESC LIMIT 1")?
        .query_row([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if chars < SHARD_CHARS {
        return Ok(n);
    }
    tx.execute("UPDATE shards SET tidy=1 WHERE n=?", [n])?;
    add_shard(tx, n + 1, next_id)?;
    Ok(n + 1)
}

/// Adds a message to the archive, the search index and its session's totals.
/// `None` when it is already there, or was there and has been deleted.
pub(crate) fn add_message(tx: &Connection, session: i64, new: NewMessage) -> Result<Option<i64>> {
    let size = new.text.chars().count() as i64;
    if new.id.is_none() && setting(tx, "legacy_at")?.is_some() {
        return Err(refused(
            "importing",
            "An old archive is still being taken over. Run `antimatter import` again to finish it.",
        ));
    }
    let added = tx
        .prepare_cached("INSERT OR IGNORE INTO messages(id, uuid, session, ts, role, size) VALUES(?,?,?,?,?,?)")?
        .execute(params![new.id, new.uuid, session, new.ts, new.role as i64, size])?;
    if added == 0 {
        if new.id.is_some() {
            check_known(tx, new.uuid)?;
        }
        return Ok(None);
    }
    let id = tx.last_insert_rowid();
    tx.prepare_cached("INSERT INTO bodies VALUES(?,?)")?
        .execute(params![id, new.packed.unwrap_or_else(|| pack(new.text))])?;
    let shard = open_shard(tx, id)?;
    let owned;
    let folded = match new.folded {
        Some(f) => f,
        None => {
            owned = fold(new.text);
            &owned
        }
    };
    tx.prepare_cached(&format!("INSERT INTO fts_{shard}(rowid, body) VALUES(?,?)"))?.execute(params![id, folded])?;
    tx.prepare_cached("UPDATE shards SET chars=chars+? WHERE n=?")?.execute([size, shard])?;
    let asked = (new.role == Role::User).then(|| head(new.text, 400));
    let kind = if new.text.starts_with(AUTOMATED) { Kind::Automated } else { Kind::Chat };
    tx.prepare_cached(
        "UPDATE sessions SET
           kind = CASE WHEN asked IS NULL AND ?2 IS NOT NULL AND kind=1 THEN ?3 ELSE kind END,
           asked = coalesce(asked, ?2),
           first_ts = CASE WHEN first_ts=0 OR (?4>0 AND ?4<first_ts) THEN ?4 ELSE first_ts END,
           last_ts = max(last_ts, ?4),
           first_id = CASE WHEN first_id=0 OR ?5<first_id THEN ?5 ELSE first_id END,
           last_id = max(last_id, ?5),
           live_id = CASE WHEN ?6 THEN max(live_id, ?5) ELSE live_id END,
           count = count+1, chars = chars+?7, folds = folds+?6
         WHERE n=?1",
    )?
    .execute(params![session, asked, kind as i64, new.ts, id, new.role == Role::Summary, size])?;
    Ok(Some(id))
}

/// A message with a number of its own was not added. That is fine if it is there already; if another
/// one has its number, it would be lost without a word.
pub(crate) fn check_known(tx: &Connection, uuid: &str) -> Result<()> {
    if tx.prepare_cached("SELECT 1 FROM messages WHERE uuid=?")?.exists([uuid])? {
        return Ok(());
    }
    Err(refused("clash", "Another message already has the number of one that is being taken over."))
}

/// The index a message is in.
fn shard_of(tx: &Connection, id: i64) -> Result<i64> {
    let sql = "SELECT n FROM shards WHERE first_id<=? ORDER BY first_id DESC, n DESC LIMIT 1";
    Ok(tx.prepare_cached(sql)?.query_row([id], |r| r.get(0))?)
}

/// Takes a message out of the search index and returns the index it was in.
fn unindex(tx: &Connection, id: i64) -> Result<i64> {
    let shard = shard_of(tx, id)?;
    tx.prepare_cached(&format!("DELETE FROM fts_{shard} WHERE rowid=?"))?.execute([id])?;
    Ok(shard)
}

/// Gives a message another text under the same number.
pub(crate) fn rewrite(tx: &Connection, id: i64, text: &str) -> Result<()> {
    set_text(tx, id, text)?;
    let session = tx.query_row("SELECT session FROM messages WHERE id=?", [id], |r| r.get(0))?;
    recount(tx, session)
}

/// Like [`rewrite`], but the caller has to [`recount`] the chat.
pub(crate) fn set_text(tx: &Connection, id: i64, text: &str) -> Result<()> {
    let shard = unindex(tx, id)?;
    tx.execute(&format!("INSERT INTO fts_{shard}(rowid, body) VALUES(?,?)"), params![id, fold(text)])?;
    tx.execute("UPDATE bodies SET text=? WHERE id=?", params![pack(text), id])?;
    tx.execute("UPDATE messages SET size=? WHERE id=?", params![text.chars().count() as i64, id])?;
    Ok(())
}

/// Sees to it that the words these messages have now leave the indexes for good when they are merged next.
pub(crate) fn leave_index(tx: &Connection, ids: &[i64]) -> Result<()> {
    for &id in ids {
        tx.prepare_cached("UPDATE shards SET tidy=1 WHERE n=?")?.execute([shard_of(tx, id)?])?;
    }
    // Nothing tells which words only these messages had, so the list is made anew, without them.
    if !ids.is_empty() {
        new_words_round(tx)?;
    }
    Ok(())
}

/// Throws the list of words away; it is made anew in the background.
pub(crate) fn new_words_round(tx: &Connection) -> Result<()> {
    tx.execute_batch("DELETE FROM words; DELETE FROM listed;")?;
    let round = setting(tx, WORDS_ROUND)?.and_then(|r| r.parse::<u64>().ok()).unwrap_or(0);
    set_setting(tx, WORDS_ROUND, Some(&(round + 1).to_string()))
}

/// Deletes messages for good: like [`remove`], and the last traces of their words go as well.
pub(crate) fn erase(tx: &Connection, ids: &[i64], keep_rows: bool) -> Result<usize> {
    leave_index(tx, ids)?;
    remove(tx, ids, keep_rows)
}

/// Takes the text of messages out of the archive. With `keep_rows` the empty rows stay, so that the
/// same messages are not imported again. Returns how many there were.
pub(crate) fn remove(tx: &Connection, ids: &[i64], keep_rows: bool) -> Result<usize> {
    let mut gone = 0;
    let mut sessions: Vec<i64> = Vec::new();
    for &id in ids {
        let found = tx
            .prepare_cached("SELECT session FROM messages WHERE id=? AND size>0")?
            .query_row([id], |r| r.get::<_, i64>(0))
            .optional()?;
        let Some(session) = found else { continue };
        if !sessions.contains(&session) {
            sessions.push(session);
        }
        unindex(tx, id)?;
        tx.prepare_cached("DELETE FROM bodies WHERE id=?")?.execute([id])?;
        let end = if keep_rows { "UPDATE messages SET size=0 WHERE id=?" } else { "DELETE FROM messages WHERE id=?" };
        tx.prepare_cached(end)?.execute([id])?;
        tx.prepare_cached("DELETE FROM touched WHERE session=? AND id=?")?.execute([session, id])?;
        tx.prepare_cached("DELETE FROM ledger WHERE id=?")?.execute([id])?;
        gone += 1;
    }
    for column in ["source", "replaced"] {
        tx.execute(
            &format!(
                "UPDATE ledger SET {column}=0 WHERE {column}<>0
                 AND NOT EXISTS(SELECT 1 FROM messages m WHERE m.id=ledger.{column} AND m.size>0)"
            ),
            [],
        )?;
    }
    for n in sessions {
        recount(tx, n)?;
    }
    Ok(gone)
}

pub(crate) fn recount(tx: &Connection, session: i64) -> Result<()> {
    tx.execute(
        "UPDATE sessions SET (first_ts, last_ts, first_id, last_id, live_id, count, chars, folds) =
           (SELECT coalesce(min(nullif(ts,0)),0), coalesce(max(ts),0), coalesce(min(id),0), coalesce(max(id),0),
                   coalesce(max(CASE WHEN role=4 THEN id END),0), count(*), coalesce(sum(size),0), coalesce(sum(role=4),0)
            FROM messages WHERE session=?1 AND size>0) WHERE n=?1",
        [session],
    )?;
    let first: Option<i64> = tx
        .query_row(
            "SELECT id FROM messages WHERE session=? AND role=1 AND size>0 ORDER BY id LIMIT 1",
            [session],
            |r| r.get(0),
        )
        .optional()?;
    let asked = first.map(|id| body(tx, id)).transpose()?;
    tx.execute("UPDATE sessions SET asked=? WHERE n=?", params![asked.as_deref().map(|t| head(t, 400)), session])?;
    Ok(())
}
