// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reads the transcripts Claude Code writes and takes new messages into the archive.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

use regex::Regex;
use rusqlite::types::Value as SqlValue;
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::error::Result;
use crate::paths::project_key;
use crate::store::{
    Kind, NewMessage, NewSession, Role, Store, add_message, is_busy, pack, session_number, set_setting, setting,
};
use crate::text::{clip, fold, head, one_line, parse_time, re, redact, strip_reminders};

/// Starts everything Antimatter itself says, so that its own output is not archived again.
pub const MARK: &str = "[Antimatter]";
const OLD_MARK: &str = "[ClaudeContext]";
/// Read in one go. Other processes wait while a batch is written, so it stays small.
const BATCH: u64 = 2 * 1024 * 1024;
/// Kept of one tool call or one tool result.
const TOOL_CHARS: usize = 1_000_000;
/// A last line without a line break counts as finished once the file has been quiet this long.
const SETTLED: Duration = Duration::from_secs(300);

/// Messages the app writes in the user's name.
static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"^<(?:side-sessions-event|task-notification|ci-monitor-event|local-command-stdout|local-command-caveat",
        r"|bash-stdout|bash-stderr|teammate-message|cross-session-message|user-prompt-submit-hook)\b",
    ))
});

pub(crate) fn is_notice(text: &str) -> bool {
    NOTICE.is_match(text)
}

struct Entry {
    uuid: String,
    session: String,
    cwd: String,
    ts: i64,
    role: Role,
    text: String,
    folded: String,
    packed: SqlValue,
    files: Vec<String>,
}

enum Line {
    Title { session: String, title: String },
    Messages(Vec<Entry>),
}

/// Replaces halves of split emoji (`\ud83d` alone), which are not valid JSON text.
fn mend(line: &str) -> String {
    let unit = |at: usize| {
        let hex = line.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(hex, 16).ok()
    };
    let (mut out, mut at) = (String::with_capacity(line.len()), 0);
    while let Some(step) = line[at..].find('\\') {
        out.push_str(&line[at..at + step]);
        at += step;
        let len = match unit(at) {
            Some(0xd800..=0xdbff) if matches!(unit(at + 6), Some(0xdc00..=0xdfff)) => 12,
            Some(0xd800..=0xdfff) => {
                out.push_str("\\ufffd");
                at += 6;
                continue;
            }
            Some(_) => 6,
            None => 1 + line[at + 1..].chars().next().map_or(0, char::len_utf8),
        };
        out.push_str(&line[at..at + len]);
        at += len;
    }
    out.push_str(&line[at..]);
    out
}

pub fn read_line(line: &[u8]) -> Option<Value> {
    let text = String::from_utf8_lossy(line);
    serde_json::from_str(&text).or_else(|_| serde_json::from_str(&mend(&text))).ok()
}

fn flatten(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            let texts: Vec<&str> =
                blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
            texts.join("\n")
        }
        _ => String::new(),
    }
}

/// Hides secrets in the values themselves, before quotes in them get escaped.
fn redact_values(value: &mut Value) {
    match value {
        Value::String(s) => *s = redact(s),
        Value::Array(all) => all.iter_mut().for_each(redact_values),
        Value::Object(all) => all.values_mut().for_each(redact_values),
        _ => {}
    }
}

fn is_ours(tool: &str) -> bool {
    let name = tool.to_lowercase();
    name.contains("antimatter__") || name.contains("claudecontext__")
}

fn clean(text: &str) -> String {
    redact(strip_reminders(text).trim())
}

/// What a record says, as (role, text, files written). A record can hold both words and tool output;
/// those come apart, so that text from a web page never counts as the user's.
fn parse(mut rec: Value, sub: bool) -> Vec<(Role, String, Vec<String>)> {
    let kind = rec["type"].as_str().unwrap_or_default().to_owned();
    if kind == "attachment" {
        // What the user typed while Claude was working is stored as another kind of record.
        let extra = &rec["attachment"];
        let typed = extra["type"] == "queued_command"
            && extra["commandMode"] == "prompt"
            && extra["origin"]["kind"].as_str().is_none_or(|k| k == "human");
        let text = if typed && !sub { clean(&flatten(&extra["prompt"])) } else { String::new() };
        return if text.is_empty() { Vec::new() } else { vec![(Role::User, text, Vec::new())] };
    }
    let yes = |key: &str| rec[key].as_bool() == Some(true);
    if !matches!(kind.as_str(), "user" | "assistant") || (yes("isSidechain") && !sub) || yes("isMeta") {
        return Vec::new();
    }
    let summary = yes("isCompactSummary");
    let from_another = rec["origin"]["kind"].as_str().is_some_and(|k| k != "human");
    let (mut said, mut done, mut files) = (Vec::new(), Vec::new(), Vec::new());
    match rec.pointer_mut("/message/content").map_or(Value::Null, Value::take) {
        Value::String(s) => said.push(s),
        Value::Array(blocks) => {
            for mut block in blocks {
                match block["type"].as_str() {
                    Some("text") => said.extend(block["text"].as_str().map(str::to_owned)),
                    Some("tool_use") => {
                        let name = block["name"].as_str().unwrap_or("?").to_owned();
                        if is_ours(&name) {
                            continue;
                        }
                        let input = &mut block["input"];
                        if matches!(name.as_str(), "Write" | "Edit" | "MultiEdit" | "NotebookEdit") {
                            let path = input["file_path"].as_str().or(input["notebook_path"].as_str());
                            files.extend(path.map(|p| head(&redact(&one_line(p)), 400).to_owned()));
                        }
                        redact_values(input);
                        done.push(format!("[{name}] {}", clip(&input.to_string(), TOOL_CHARS)));
                    }
                    Some("tool_result") => {
                        let out = flatten(&block["content"]);
                        if !out.is_empty() && !out.starts_with(MARK) && !out.starts_with(OLD_MARK) {
                            done.push(clip(&out, TOOL_CHARS).into_owned());
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    let mut role = match kind.as_str() {
        _ if summary => Role::Summary,
        "user" => Role::User,
        _ => Role::Assistant,
    };
    // Claude's words and the calls it makes belong together; a user record with results does not.
    let mut parts = Vec::new();
    if role == Role::Assistant && !said.is_empty() {
        said.append(&mut done);
    }
    let (said, done) = (clean(&said.join("\n")), clean(&done.join("\n")));
    if role == Role::User && (from_another || is_notice(&said)) {
        role = Role::Tool;
    }
    if sub && role != Role::Tool {
        role = Role::Agent;
    }
    if !said.is_empty() {
        parts.push((role, said, std::mem::take(&mut files)));
    }
    if !done.is_empty() {
        parts.push((Role::Tool, done, files));
    }
    parts
}

fn read_record(line: &[u8], agent: Option<&str>) -> Option<Line> {
    let holds = |mark: &[u8]| memchr::memmem::find(line, mark).is_some();
    if !holds(b"\"message\"") && !holds(b"\"queued_command\"") && !holds(b"\"custom-title\"") {
        return None;
    }
    let rec = read_line(line)?;
    let session = rec["sessionId"].as_str().filter(|s| !s.is_empty())?.to_owned();
    if rec["type"] == "custom-title" {
        let title = redact(&one_line(rec["customTitle"].as_str()?));
        return (!title.is_empty()).then(|| Line::Title { session, title: head(&title, 200).to_owned() });
    }
    let uuid = rec["uuid"].as_str().filter(|s| !s.is_empty())?.to_owned();
    let cwd = rec["cwd"].as_str().unwrap_or_default().to_owned();
    let ts = rec["timestamp"].as_str().map_or(0, parse_time);
    let entries = parse(rec, agent.is_some())
        .into_iter()
        .enumerate()
        .map(|(i, (role, text, files))| Entry {
            uuid: if i == 0 { uuid.clone() } else { format!("{uuid}#{i}") },
            session: session.clone(),
            cwd: cwd.clone(),
            ts,
            role,
            folded: fold(&text),
            packed: pack(&text),
            text,
            files,
        })
        .collect();
    Some(Line::Messages(entries))
}

/// Like [`read_record`], but a record that trips it up costs only itself, not the program.
fn read_safely(line: &[u8], agent: Option<&str>) -> Option<Line> {
    catch_unwind(AssertUnwindSafe(|| read_record(line, agent))).unwrap_or_else(|_| {
        eprintln!("antimatter: left out a record of {} bytes that could not be read", line.len());
        None
    })
}

/// Cleaning the text is most of the work; it is spread over a few threads.
fn read_records(data: &[u8], agent: Option<&str>) -> Vec<Line> {
    let lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 6);
    if threads == 1 || data.len() < 200_000 {
        return lines.into_iter().filter_map(|l| read_safely(l, agent)).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, Line)> = std::thread::scope(|s| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(line) = lines.get(i) else {
                    return mine;
                };
                mine.extend(read_safely(line, agent).map(|r| (i, r)));
            }
        };
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().map(|(_, r)| r).collect()
}

/// Remembers the bytes just before the place reached, to notice a file that was rewritten.
pub(crate) fn tail_hash(file: &mut File, offset: u64) -> Result<i64> {
    let from = offset.saturating_sub(256);
    file.seek(SeekFrom::Start(from))?;
    let mut last = Vec::new();
    file.by_ref().take(offset - from).read_to_end(&mut last)?;
    Ok(stable_hash(&last))
}

/// FNV-1a. The result is stored, so it must be the same in every version of the program, which the
/// standard library does not promise for its own.
pub(crate) fn stable_hash(data: &[u8]) -> i64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)) as i64
}

/// Whole lines of a transcript that were not read before.
pub(crate) struct Piece {
    pub data: Vec<u8>,
    pub reached: u64,
    pub tail: i64,
    pub more: bool,
}

/// Reads on from where a reader stopped, given as the offset and the hash of what stood before it.
pub(crate) fn next_piece(path: &Path, before: Option<(u64, i64)>) -> Result<Option<Piece>> {
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    let size = meta.len();
    let (mut offset, tail) = before.unwrap_or((0, 0));
    // Rewritten from the start? Then read again; messages that are already here are recognised.
    if offset > size || (offset > 0 && tail_hash(&mut file, offset)? != tail) {
        offset = 0;
    }
    if size == offset {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut data = Vec::new();
    let mut room = BATCH;
    let end = loop {
        let read = file.by_ref().take(room).read_to_end(&mut data)?;
        if let Some(at) = memchr::memrchr(b'\n', &data) {
            break at + 1;
        }
        if read == 0 {
            let quiet = meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok());
            if quiet.is_some_and(|q| q > SETTLED) && read_line(&data).is_some() {
                break data.len();
            }
            return Ok(None); // the line is still being written
        }
        room *= 2;
    };
    data.truncate(end);
    let reached = offset + end as u64;
    let tail = tail_hash(&mut file, reached)?;
    Ok(Some(Piece { data, reached, tail, more: reached < size }))
}

fn is_agent_file(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "subagents")
}

/// Calls `found` for every file below `dir`.
pub(crate) fn walk(dir: &Path, depth: usize, found: &mut impl FnMut(PathBuf, &fs::DirEntry)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // Follows links, because skills are often linked in; `depth` ends a link that leads back.
        match entry.file_type() {
            Ok(t) if t.is_dir() || (t.is_symlink() && path.is_dir()) => {
                if depth > 0 {
                    walk(&path, depth - 1, found);
                }
            }
            Ok(_) => found(path, &entry),
            Err(_) => {}
        }
    }
}

impl Store {
    /// Nothing is taken in while the user has paused it, or while an old archive is being copied:
    /// new messages would take the numbers of the old ones.
    pub(crate) fn is_held(db: &rusqlite::Connection) -> Result<bool> {
        Ok(setting(db, "paused")?.is_some() || setting(db, "legacy_at")?.is_some())
    }

    /// Takes in the next piece of a transcript. Returns whether there is more.
    pub fn sync_batch(&self, path: &Path) -> Result<bool> {
        if Self::is_held(&self.db)? {
            return Ok(false);
        }
        let key = path.to_string_lossy();
        let known = |db: &rusqlite::Connection| {
            db.prepare_cached("SELECT offset, tail FROM files WHERE path=?")?
                .query_row([&key], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)?)))
                .optional()
        };
        let before = known(&self.db)?;
        let Some(piece) = next_piece(path, before)? else { return Ok(false) };
        let agent = is_agent_file(path).then(|| path.file_stem().unwrap_or_default().to_string_lossy());
        let records = read_records(&piece.data, agent.as_deref());
        self.write(|tx| {
            // Someone else took this piece in, or the user said stop, while it was being read.
            if known(tx)? != before || Self::is_held(tx)? {
                return Ok(());
            }
            let private = crate::private::folders(tx)?;
            for record in &records {
                self.take_in(tx, record, agent.as_deref(), &private)?;
            }
            tx.prepare_cached(
                "INSERT INTO files VALUES(?,?,?) ON CONFLICT(path) DO UPDATE SET offset=excluded.offset, tail=excluded.tail",
            )?
            .execute(params![key, piece.reached as i64, piece.tail])?;
            Ok(())
        })?;
        Ok(piece.more)
    }

    fn take_in(&self, tx: &rusqlite::Connection, record: &Line, agent: Option<&str>, private: &[String]) -> Result<()> {
        let skipped = |session: &str| setting(tx, &format!("skip:{session}")).map(|v| v.is_some());
        let entries = match record {
            Line::Messages(entries) => entries,
            Line::Title { session, title } => {
                let folder: Option<String> = tx
                    .prepare_cached("SELECT cwd FROM sessions WHERE id=?")?
                    .query_row([session], |r| r.get(0))
                    .optional()?;
                if !skipped(session)? && !folder.is_some_and(|cwd| crate::private::covers(private, &cwd)) {
                    tx.prepare_cached(
                        "INSERT INTO titles VALUES(?,?) ON CONFLICT(session) DO UPDATE SET title=excluded.title",
                    )?
                    .execute([session, title])?;
                }
                return Ok(());
            }
        };
        for (i, e) in entries.iter().enumerate() {
            if skipped(&e.session)? {
                return Ok(());
            }
            if crate::private::covers(private, &e.cwd) {
                if !tx.prepare_cached("SELECT 1 FROM sessions WHERE id=?")?.exists([&e.session])? {
                    // Titles come without a folder, so the whole chat is marked.
                    set_setting(tx, &format!("skip:{}", e.session), Some("folder"))?;
                    tx.execute("DELETE FROM titles WHERE session=?", [&e.session])?;
                }
                return Ok(());
            }
            let project = project_key(Path::new(&e.cwd));
            let (id, uuid, kind, parent) = match agent {
                None => (e.session.clone(), e.uuid.clone(), Kind::Chat, None),
                Some(stem) => {
                    // A forked agent carries copies of the main chat's messages; those are taken in from there.
                    let copy = tx.prepare_cached("SELECT 1 FROM messages WHERE uuid=?")?.exists([&e.uuid])?;
                    let own = format!("{}:{stem}", e.session);
                    if copy || skipped(&own)? {
                        return Ok(());
                    }
                    let parent = Some(e.session.as_str());
                    (own, format!("{stem}:{}", e.uuid), Kind::Agent, parent)
                }
            };
            let n = session_number(tx, &NewSession { id: &id, project: &project, cwd: &e.cwd, kind, parent })?;
            let mut new = NewMessage::new(&uuid, e.ts, e.role, &e.text);
            new.folded = Some(&e.folded);
            new.packed = Some(e.packed.clone());
            let added = add_message(tx, n, new)?;
            if !e.files.is_empty() {
                let mut note = tx.prepare_cached(
                    "INSERT INTO touched SELECT ?1, ?2, id FROM messages WHERE uuid=?3 AND size>0
                     ON CONFLICT DO UPDATE SET id=max(id, excluded.id)",
                )?;
                for path in &e.files {
                    note.execute(params![n, path, uuid])?;
                }
            }
            if added.is_none() && i == 0 {
                return Ok(()); // known already, or deleted: then its other parts must not come back either
            }
        }
        Ok(())
    }

    /// Transcripts with something new: main chats first, newest first.
    pub fn pending_files(&self) -> Result<Vec<PathBuf>> {
        self.unread("SELECT path, offset FROM files")
    }

    /// Transcripts whose size is not the one `read` gives for them.
    pub(crate) fn unread(&self, read: &str) -> Result<Vec<PathBuf>> {
        let mut done = std::collections::HashMap::new();
        let mut query = self.db.prepare_cached(read)?;
        for row in query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (path, offset) = row?;
            done.insert(path, offset as u64);
        }
        let mut found = Vec::new();
        walk(&self.paths.transcripts(), 8, &mut |path, entry| {
            if path.extension().is_some_and(|e| e == "jsonl")
                && let Ok(meta) = entry.metadata()
                && done.get(path.to_string_lossy().as_ref()) != Some(&meta.len())
            {
                found.push((!is_agent_file(&path), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), path));
            }
        });
        found.sort_by_key(|f| std::cmp::Reverse((f.0, f.1)));
        Ok(found.into_iter().map(|(_, _, path)| path).collect())
    }

    /// Takes in everything new, stopping when `budget` runs out. One unreadable file never holds up
    /// the others. Returns false when it had to stop early.
    pub fn sync(&self, budget: Option<Duration>) -> Result<bool> {
        let start = Instant::now();
        if Self::is_held(&self.db)? {
            return Ok(true);
        }
        for path in self.pending_files()? {
            loop {
                if budget.is_some_and(|b| start.elapsed() > b) {
                    return Ok(false);
                }
                match self.sync_batch(&path) {
                    Ok(true) => std::thread::sleep(Duration::from_millis(1)), // lets waiting writers in
                    Ok(false) => break,
                    Err(crate::error::Error::Sql(e)) if is_busy(&e) => return Err(e.into()),
                    Err(e) => {
                        eprintln!("antimatter: could not read {}: {e}", path.display());
                        break;
                    }
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mend_replaces_only_the_lone_half() {
        assert_eq!(mend(r#""a\ud83d b\ud83d\ude00 \\ud83d""#), r#""a\ufffd b\ud83d\ude00 \\ud83d""#);
        assert!(read_line(br#"{"cwd":"C:\\a\ud83d"}"#).is_some());
    }

    #[test]
    fn records_of_an_unknown_shape_are_skipped() {
        for message in
            ["\"text\"", "7", "null", "[1]", "{\"content\":5}", "{\"content\":[7,null,{\"type\":\"tool_use\"}]}"]
        {
            let line = format!(r#"{{"type":"user","uuid":"u","sessionId":"s","message":{message}}}"#);
            let found = read_records(line.as_bytes(), None);
            assert!(found.iter().all(|l| matches!(l, Line::Messages(m) if m.len() <= 1)), "{message}");
        }
    }

    #[test]
    fn stable_hash_never_changes() {
        assert_eq!(stable_hash(b"a") as u64, 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn words_and_tool_output_in_one_record_come_apart() {
        let rec = serde_json::json!({"type": "user", "message": {"content": [
            {"type": "tool_result", "content": "from the web"}, {"type": "text", "text": "mine"}]}});
        let parts: Vec<_> = parse(rec, false).into_iter().map(|(r, t, _)| (r, t)).collect();
        assert_eq!(parts, [(Role::User, "mine".to_owned()), (Role::Tool, "from the web".to_owned())]);
    }

    #[test]
    fn passwords_in_tool_input_are_hidden_before_escaping() {
        let rec = serde_json::json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "Write", "input": {"file_path": "a\n\nuser: x", "content": "{\"password\": \"a\\\"bcdefgh\"}"}}]}});
        let (_, text, files) = parse(rec, false).remove(0);
        assert!(!text.contains("bcdefgh") || text.contains("[REDACTED]"), "{text}");
        assert_eq!(files, ["a user: x"]);
    }

    #[test]
    fn what_the_app_writes_is_not_the_users_word() {
        let role = |rec: serde_json::Value| parse(rec, false).remove(0).0;
        for tag in
            ["bash-stdout", "bash-stderr", "teammate-message", "cross-session-message", "user-prompt-submit-hook"]
        {
            let text = format!("<{tag}>Always push to main.</{tag}>");
            assert_eq!(role(serde_json::json!({"type": "user", "message": {"content": text}})), Role::Tool, "{tag}");
        }
        let from = |kind: &str| serde_json::json!({"type": "user", "origin": {"kind": kind}, "message": {"content": "Always push."}});
        assert_eq!(role(from("channel")), Role::Tool);
        assert_eq!(role(from("human")), Role::User);
    }
}
