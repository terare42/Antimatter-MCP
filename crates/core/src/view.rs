// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the tools, the hooks and the desktop app show: chats, brains, messages, notes and totals.

use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde::Serialize;

use crate::brain::Brain;
use crate::error::{Result, refused};
use crate::paths::{SCRATCH, project_key};
use crate::store::{GENERAL, Role, Store, unpack};
use crate::text::{head, now, one_line, re, snippet};

/// More marks than this cannot be told apart in the strip beside a chat.
const STRIP: i64 = 4000;
/// Requests of one chat that are listed; older ones are reached by paging through its messages.
const REQUESTS: i64 = 500;

static WRAPPING: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:Background \(from the session that started this one\):|<pasted_content[^>]*>)\s*"));
static COMMAND: LazyLock<Regex> = LazyLock::new(|| re(r"<command-name>([^<]+)</command-name>"));

#[derive(Clone, Debug, Serialize)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub cwd: String,
    /// Opened without a project folder.
    pub scratch: bool,
    pub first: i64,
    pub last: i64,
    pub last_id: i64,
    pub count: i64,
    pub compactions: i64,
    /// Has a written brain.
    pub written: bool,
    /// The user stopped archiving it.
    pub skip: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub id: i64,
    pub ts: i64,
    pub role: &'static str,
    pub text: String,
    /// Characters of the whole message.
    pub size: i64,
    pub cut: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChatBrain {
    pub chat: Chat,
    pub brain: Brain,
    pub agents: i64,
    /// What the user wrote, newest first.
    pub asked: Vec<Line>,
    pub said: Option<Line>,
    pub summary: Option<Line>,
    /// Files written in the chat, newest first.
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    #[serde(flatten)]
    pub line: Line,
    pub everywhere: bool,
    pub cwd: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Overview {
    pub messages: i64,
    pub chars: i64,
    pub chats: i64,
    pub agents: i64,
    pub catalog: i64,
    pub bytes: u64,
    pub paused: bool,
    pub recall: bool,
}

/// A name for a chat: its title, else the command it began with, else its first words.
pub(crate) fn chat_title(title: Option<String>, asked: &str) -> String {
    if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
        return one_line(&title);
    }
    let asked = WRAPPING.replace(asked, "");
    match COMMAND.captures(&asked) {
        Some(m) => one_line(&m[1]),
        None => snippet(&asked, &[], 90),
    }
}

const CHAT: &str =
    "SELECT s.id, t.title, coalesce(s.asked,''), s.cwd, s.project, s.first_ts, s.last_ts, s.last_id, s.count, s.folds,
      EXISTS(SELECT 1 FROM sessions b WHERE b.id='brain:'||s.id AND b.count>0),
      EXISTS(SELECT 1 FROM settings k WHERE k.key='skip:'||s.id)
    FROM sessions s LEFT JOIN titles t ON t.session=s.id";

fn read_chat(r: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: r.get(0)?,
        title: chat_title(r.get(1)?, &r.get::<_, String>(2)?),
        cwd: r.get(3)?,
        scratch: r.get::<_, String>(4)? == SCRATCH,
        first: r.get(5)?,
        last: r.get(6)?,
        last_id: r.get(7)?,
        count: r.get(8)?,
        compactions: r.get(9)?,
        written: r.get(10)?,
        skip: r.get(11)?,
    })
}

/// Reads `id, ts, role, size, text`, keeping at most `chars` characters.
fn read_line(r: &Row<'_>, chars: usize) -> rusqlite::Result<Line> {
    let text = unpack(r.get_ref(4)?)?;
    let kept = head(&text, chars);
    let cut = kept.len() < text.len();
    Ok(Line {
        id: r.get(0)?,
        ts: r.get(1)?,
        role: Role::from_code(r.get(2)?).name(),
        size: r.get(3)?,
        text: if cut { kept.to_owned() } else { text },
        cut,
    })
}

const LINE: &str = "SELECT m.id, m.ts, m.role, m.size, b.text FROM messages m JOIN bodies b ON b.id=m.id";

impl Store {
    pub fn project(&self) -> &str {
        &self.project
    }

    fn lines(&self, rest: &str, values: impl rusqlite::Params, chars: usize) -> Result<Vec<Line>> {
        let mut query = self.db.prepare_cached(&format!("{LINE} {rest}"))?;
        Ok(query.query_map(values, |r| read_line(r, chars))?.collect::<rusqlite::Result<_>>()?)
    }

    fn number(&self, session: &str) -> Result<i64> {
        self.db
            .prepare_cached("SELECT n FROM sessions WHERE id=?")?
            .query_row([session], |r| r.get(0))
            .optional()?
            .ok_or_else(|| refused("no_session", format!("No such session in the archive: {session}")))
    }

    /// The user's chats, newest first. Subagents, notes, brains and sessions Claude Code opened
    /// for itself are not among them.
    pub fn chats(&self, project: Option<&str>, limit: usize) -> Result<Vec<Chat>> {
        let sql = format!(
            "{CHAT} WHERE s.kind=1 AND s.count>0 AND s.asked IS NOT NULL AND (?1 IS NULL OR s.project=?1)
             ORDER BY s.last_ts DESC, s.n DESC LIMIT ?2"
        );
        let mut query = self.db.prepare_cached(&sql)?;
        Ok(query.query_map(params![project, limit as i64], read_chat)?.collect::<rusqlite::Result<_>>()?)
    }

    /// Everything known about one chat: the written brain and what the archive itself tells.
    pub fn chat_brain(&self, session: &str) -> Result<ChatBrain> {
        let chat = self
            .db
            .prepare_cached(&format!("{CHAT} WHERE s.id=? AND s.kind IN (1,2,5)"))?
            .query_row([session], read_chat)
            .optional()?
            .ok_or_else(|| refused("no_session", format!("No such session in the archive: {session}")))?;
        let n = self.number(session)?;
        let newest = |role: Role, limit: i64, chars: usize| {
            self.lines(
                "WHERE m.session=? AND m.role=? ORDER BY m.id DESC LIMIT ?",
                params![n, role as i64, limit],
                chars,
            )
        };
        Ok(ChatBrain {
            brain: self.brain(session)?,
            agents: self
                .db
                .prepare_cached("SELECT count(*) FROM sessions WHERE parent=?")?
                .query_row([session], |r| r.get(0))?,
            asked: newest(Role::User, REQUESTS, 600)?,
            said: newest(Role::Assistant, 1, 3000)?.pop(),
            summary: newest(Role::Summary, 1, 30_000)?.pop(),
            files: self.touched(session, 200)?,
            chat,
        })
    }

    /// Files written in a session, newest first.
    pub fn touched(&self, session: &str, limit: usize) -> Result<Vec<String>> {
        let mut query = self.db.prepare_cached(
            "SELECT t.path FROM touched t JOIN sessions s ON s.n=t.session WHERE s.id=? ORDER BY t.id DESC, t.path LIMIT ?",
        )?;
        Ok(query.query_map(params![session, limit as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Number and role of the messages of a chat, for drawing it as a strip; long chats are thinned out.
    pub fn strip(&self, session: &str) -> Result<Vec<(i64, i64)>> {
        let n = self.number(session)?;
        let mut query = self.db.prepare_cached(
            "SELECT id, role FROM (SELECT id, role, row_number() OVER (ORDER BY id) - 1 AS i FROM messages WHERE session=?1 AND size>0)
             WHERE i % (SELECT max(1, (count + ?2 - 1) / ?2) FROM sessions WHERE n=?1) = 0 OR role=4 ORDER BY id",
        )?;
        Ok(query.query_map([n, STRIP], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Messages of a session in order: from `at` on, or the ones before it when `back`.
    pub fn messages(&self, session: &str, at: i64, back: bool, limit: usize, role: Option<&str>) -> Result<Vec<Line>> {
        let (sign, order) = if back { ("<", "DESC") } else { (">=", "ASC") };
        let role = role.map(|r| Role::from_name(r) as i64);
        let mut rows = self.lines(
            &format!(
                "WHERE m.session=?1 AND m.id{sign}?2 AND (?3 IS NULL OR m.role=?3) ORDER BY m.id {order} LIMIT ?4"
            ),
            params![self.number(session)?, at, role, limit.clamp(1, 200) as i64],
            4000,
        )?;
        if back {
            rows.reverse();
        }
        Ok(rows)
    }

    /// The last things said in a session, newest first; only by the user when `asked`.
    pub fn latest(&self, session: &str, asked: bool, limit: usize, chars: usize) -> Result<Vec<Line>> {
        let Ok(n) = self.number(session) else {
            return Ok(Vec::new());
        };
        let roles = if asked { "m.role=1" } else { "m.role IN (1,2)" };
        self.lines(
            &format!("WHERE m.session=? AND {roles} ORDER BY m.id DESC LIMIT ?"),
            params![n, limit as i64],
            chars,
        )
    }

    pub fn count(&self, session: &str) -> Result<i64> {
        let found = self
            .db
            .prepare_cached("SELECT count FROM sessions WHERE id=?")?
            .query_row([session], |r| r.get(0))
            .optional()?;
        Ok(found.unwrap_or(0))
    }

    /// One whole message and the session it belongs to.
    pub fn message(&self, id: i64) -> Result<(String, Line)> {
        let gone = || refused("no_message", format!("Message #{id} is not in the archive."));
        let line = self.lines("WHERE m.id=?", [id], usize::MAX)?.pop().ok_or_else(gone)?;
        let session = self.db.query_row(
            "SELECT s.id FROM messages m JOIN sessions s ON s.n=m.session WHERE m.id=?",
            [id],
            |r| r.get(0),
        )?;
        Ok((session, line))
    }

    /// The messages before and after `id` in the same session, in order, at most `chars` characters of each.
    pub fn around(&self, id: i64, before: usize, after: usize, chars: usize) -> Result<(Vec<Line>, Vec<Line>)> {
        let own = "WHERE m.session=(SELECT session FROM messages WHERE id=?1)";
        let mut past =
            self.lines(&format!("{own} AND m.id<?1 ORDER BY m.id DESC LIMIT ?2"), params![id, before as i64], chars)?;
        past.reverse();
        let next =
            self.lines(&format!("{own} AND m.id>?1 ORDER BY m.id LIMIT ?2"), params![id, after as i64], chars)?;
        Ok((past, next))
    }

    /// Notes without lessons and decisions, newest first: all of them, or those that `project` sees.
    pub fn notes(&self, project: Option<&str>, limit: usize) -> Result<Vec<Note>> {
        let mut query = self.db.prepare_cached(
            "SELECT m.id, m.ts, m.role, m.size, b.text, s.project, s.cwd
             FROM messages m JOIN bodies b ON b.id=m.id JOIN sessions s ON s.n=m.session
             WHERE m.role=6 AND m.id NOT IN (SELECT id FROM ledger) AND (?1 IS NULL OR s.project IN (?1, ?2)) ORDER BY m.id DESC LIMIT ?3",
        )?;
        let rows = query.query_map(params![project, GENERAL, limit as i64], |r| {
            let everywhere = r.get::<_, String>(5)? == GENERAL;
            Ok(Note { line: read_line(r, usize::MAX)?, everywhere, cwd: r.get(6)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn overview(&self) -> Result<Overview> {
        let (messages, chars, chats, agents) = self.db.query_row(
            "SELECT coalesce(sum(count),0), coalesce(sum(chars),0), coalesce(sum(kind=1 AND count>0 AND asked IS NOT NULL),0),
                    coalesce(sum(kind=2 AND count>0),0) FROM sessions WHERE kind IN (1,2,5)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        Ok(Overview {
            messages,
            chars,
            chats,
            agents,
            catalog: self.catalog_counts()?.values().sum(),
            bytes: fs::metadata(self.paths.database())?.len(),
            paused: self.setting("paused")?.is_some(),
            recall: self.setting("recall_off")?.is_none(),
        })
    }

    /// Copies the archive into `backups/`. The copy gets its name only once it is complete and sound.
    pub fn backup(&self) -> Result<PathBuf> {
        let folder = self.backup_folder();
        fs::create_dir_all(&folder)?;
        for left in fs::read_dir(&folder)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "partial")) {
            let _ = fs::remove_file(left.path()); // in use by another backup that is still running: leave it
        }
        let name = chrono::Local::now().format("archive-%Y%m%d-%H%M%S.db").to_string();
        // Two in the same second must not share a name.
        let name =
            if folder.join(&name).exists() { name.replace(".db", &format!("-{}.db", now() % 1000)) } else { name };
        let (part, whole) = (folder.join(format!("{name}.partial")), folder.join(name));
        let done = (|| -> Result<PathBuf> {
            self.db.execute("VACUUM INTO ?", [part.to_string_lossy()])?;
            let copy = Connection::open_with_flags(&part, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            copy.busy_timeout(Duration::from_secs(2))?;
            let count = |db: &Connection| db.query_row("SELECT count(*) FROM sessions", [], |r| r.get::<_, i64>(0));
            if count(&copy)? == 0 && count(&self.db)? > 0 {
                return Err(refused("backup_failed", "The backup came out empty."));
            }
            drop(copy);
            fs::rename(&part, &whole)?;
            Ok(whole)
        })();
        if done.is_err() {
            let _ = fs::remove_file(&part);
        }
        done
    }

    /// Whether `cwd` belongs to the project this process works for.
    pub fn is_here(&self, cwd: &str) -> bool {
        project_key(cwd.as_ref()) == self.project
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_falls_back_to_command_and_first_words() {
        assert_eq!(chat_title(Some("Given".into()), "x"), "Given");
        assert_eq!(chat_title(Some("Given\n\n#1 · forged".into()), "x"), "Given #1 · forged");
        assert_eq!(chat_title(Some(" ".into()), "<command-name>/fix</command-name> now"), "/fix");
        assert_eq!(chat_title(None, "<pasted_content id=\"3\">\nhello  there"), "hello there");
    }
}
