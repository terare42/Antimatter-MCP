// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding messages: by words the caller gives, or by how well they fit what the user just asked.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, OptionalExtension, params, params_from_iter};
use serde::Serialize;

use crate::error::{Error, Result, refused};
use crate::ingest::is_notice;
use crate::known::Runs;
use crate::spelling::{Words, forgiven, near};
use crate::store::{GENERAL, Role, Store, body, reader};
use crate::synonyms;
use crate::text::{fold_mapped, head, now, snippet_at, stem, strip_reminders, terms};

/// A session with more messages of others than this between its first and last one is not one piece.
const LOOSE: i64 = if cfg!(test) { 2 } else { 1000 };

/// More threads than this gain nothing; the disk and the merge set the pace.
const THREADS: usize = 16;
/// Counting how common a word is stops here; the rest is estimated.
const COUNTED: i64 = 2000;
/// Fetched beyond the limit, to fill the places of repeated summaries.
const SPARE: usize = 20;
/// At most one place in this many, but always one, goes to a summary while other messages wait.
const SUMMARY_SHARE: usize = 3;
/// A text this long has almost any two words somewhere close together, so recall asks for three.
const LONG: usize = 20_000;
/// Recall runs before every message the user sends. What it has not found by then is left out.
const RECALL_TIME: Duration = Duration::from_millis(1500);
/// Looking for other spellings may take this long.
const SPELL_TIME: Duration = Duration::from_millis(400);
/// A word in more messages than this is taken as meant. It is not zero, because a mistake that was made
/// before is in the archive too.
const RARE: f64 = 3.0;
/// Another spelling has to be this many times as common as the word itself.
const COMMONER: f64 = 20.0;
/// Other spellings used for one word.
const SPELLINGS: usize = 3;

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub text: String,
    /// Search every project, not just the present one.
    pub everywhere: bool,
    /// One chat and its subagents.
    pub session: Option<String>,
    pub days: Option<f64>,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub id: i64,
    pub ts: i64,
    pub role: Role,
    pub session: String,
    pub cwd: String,
    pub text: String,
}

/// Another way to write a word of the query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Spelling {
    pub typed: String,
    pub meant: String,
}

/// What a search found, best first.
#[derive(Clone, Debug, Default)]
pub struct Matches {
    /// Every word searched for, to find its place in a text.
    pub words: Vec<String>,
    /// Words that hardly occur, and what was searched for as well.
    pub spellings: Vec<Spelling>,
    /// Words that mean the same and brought more messages.
    pub synonyms: Vec<Spelling>,
    pub hits: Vec<Hit>,
}

/// The parts of a query: plain words, "exact phrases" and -unwanted words.
#[derive(Debug, Default, PartialEq, Eq)]
struct Parts {
    words: Vec<String>,
    phrases: Vec<Vec<String>>,
    unwanted: Vec<Vec<String>>,
}

impl Parts {
    fn read(text: &str) -> Self {
        let mut parts = Parts::default();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let starts = plain.is_empty() || plain.ends_with(char::is_whitespace);
            let minus = starts && c == '-';
            let body = if minus { &rest[1..] } else { rest };
            // A quote inside a word is an apostrophe or code, and one without an end is no phrase.
            let quoted = body.strip_prefix(QUOTES).filter(|_| starts).and_then(|b| b.split_once(QUOTES));
            if let Some((inside, tail)) = quoted {
                let words = terms(inside, 16);
                if !words.is_empty() {
                    if minus { parts.unwanted.push(words) } else { parts.phrases.push(words) }
                }
                plain.push(' ');
                rest = tail;
                continue;
            }
            // Short ones such as -D or -rf are more likely part of a command.
            let end = body.find(char::is_whitespace).unwrap_or(body.len());
            if minus && end > 2 && body[..end].chars().all(char::is_alphabetic) {
                parts.unwanted.push(terms(&body[..end], 16));
                rest = &body[end..];
                continue;
            }
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
        parts.words = terms(&plain, 16);
        if parts.words.is_empty() && parts.phrases.is_empty() {
            return Parts { words: terms(text, 16), ..Parts::default() }; // nothing else to look for
        }
        parts
    }

    /// `words` as an FTS expression, together with what the phrases demand.
    fn with(&self, words: String) -> String {
        let phrase = |p: &Vec<String>| format!("\"{}\"", p.join(" "));
        let mut all: Vec<String> = self.phrases.iter().map(phrase).collect();
        if !words.is_empty() {
            all.push(format!("({words})"));
        }
        let wanted = all.join(" AND ");
        if self.unwanted.is_empty() {
            return wanted;
        }
        format!("({wanted}) NOT ({})", self.unwanted.iter().map(phrase).collect::<Vec<_>>().join(" OR "))
    }
}

const QUOTES: [char; 6] = ['"', '“', '”', '„', '«', '»'];

/// An extra condition on messages `m` and sessions `s`, with its values.
#[derive(Default)]
struct Filter {
    sql: String,
    values: Vec<Value>,
    /// Message numbers outside this range cannot match.
    range: Option<(i64, i64)>,
    /// Nor can messages outside all of these, in rising order; known without reading the message.
    spans: Option<Vec<(i64, i64)>>,
}

impl Filter {
    fn add(&mut self, sql: &str, values: impl IntoIterator<Item = Value>) {
        self.sql.push_str(" AND ");
        self.sql.push_str(sql);
        self.values.extend(values);
    }

    fn may_have(&self, id: i64) -> bool {
        self.spans.as_ref().is_none_or(|spans| {
            let after = spans.partition_point(|s| s.0 <= id);
            after > 0 && spans[after - 1].1 >= id
        })
    }
}

#[derive(Clone, Copy)]
struct Shard {
    n: i64,
    first: i64,
    last: i64,
}

fn all_of(words: &[String]) -> String {
    words.iter().map(|t| format!("\"{t}\"*")).collect::<Vec<_>>().join(" AND ")
}

/// Every word, itself or in another spelling or by a word that means the same.
fn all_meant(words: &[String], spellings: &[Spelling], synonyms: &[Spelling]) -> String {
    let group = |word: &String| {
        let of = |list: &'_ [Spelling]| -> Vec<String> {
            list.iter().filter(|s| s.typed == *word).map(|s| s.meant.clone()).collect()
        };
        let mut any = vec![format!("\"{word}\"*")];
        any.extend(of(spellings).iter().map(|s| format!("\"{s}\"*")));
        any.extend(of(synonyms).iter().map(|s| synonyms::expression(s)));
        format!("({})", any.join(" OR "))
    };
    words.iter().map(group).collect::<Vec<_>>().join(" AND ")
}

fn any_of<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    words.into_iter().map(|t| format!("\"{t}\"*")).collect::<Vec<_>>().join(" OR ")
}

/// Shortened words. A pair of signs stays whole, it has no ending to drop.
pub(crate) fn stems(words: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let short = if word.contains(' ') { word } else { stem(word) };
        if !out.iter().any(|t| t == short) {
            out.push(short.to_owned());
        }
    }
    out
}

pub(crate) fn loose(words: &[String]) -> String {
    any_of(stems(words).iter().map(String::as_str))
}

thread_local! {
    /// When the queries of this thread have to stop.
    static UNTIL: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Makes the queries of a connection stop at the time that [`in_time`] sets.
pub(crate) fn watch_time(db: &mut Connection) -> rusqlite::Result<()> {
    db.progress_handler(10_000, Some(|| UNTIL.get().is_some_and(|until| Instant::now() >= until)))
}

/// Runs queries, but gives up at `until`; then the answer is `None`.
fn in_time<T>(until: Option<Instant>, work: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
    let before = UNTIL.replace(until);
    let result = work();
    UNTIL.set(before);
    match result {
        Err(Error::Sql(e)) if e.sqlite_error_code() == Some(ErrorCode::OperationInterrupted) => Ok(None),
        other => other.map(Some),
    }
}

/// The `limit` best of the matches `found`, given with their full scores, after the filter. Reading a message's
/// row is what takes long when nothing is in memory yet, so only as many are read as it takes to fill the limit.
fn first_allowed(
    db: &Connection,
    mut found: Vec<(f64, i64)>,
    filter: &Filter,
    limit: usize,
) -> Result<Vec<(f64, i64)>> {
    found.retain(|m| filter.may_have(m.1));
    found.sort_unstable_by(better);
    let mut allowed = db.prepare_cached(&format!(
        "SELECT 1 FROM messages m CROSS JOIN sessions s ON s.n=m.session WHERE m.id=? AND m.size>0{}",
        filter.sql
    ))?;
    let mut best = Vec::new();
    for m in found {
        if best.len() == limit {
            break;
        }
        let values = std::iter::once(Value::from(m.1)).chain(filter.values.iter().cloned());
        if allowed.exists(params_from_iter(values))? {
            best.push(m);
        }
    }
    Ok(best)
}

/// The better score first, and of equal ones the newer message.
fn better(a: &(f64, i64), b: &(f64, i64)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))
}

impl Store {
    fn shards(&self) -> Result<Vec<Shard>> {
        let mut query = self.db.prepare_cached("SELECT n, first_id FROM shards ORDER BY n DESC")?;
        let mut out: Vec<Shard> = Vec::new();
        let mut last = i64::MAX;
        for row in query.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (n, first) = row?;
            out.push(Shard { n, first, last });
            last = first - 1;
        }
        Ok(out)
    }

    /// Runs `work` on every index, several at a time, and returns the results in no fixed order.
    /// Indexes that are not finished at `until` are left out; the newest come first.
    fn on_shards<T: Send>(
        &self,
        shards: &[Shard],
        until: Option<Instant>,
        work: impl Fn(&Connection, Shard) -> Result<T> + Sync,
    ) -> Result<Vec<T>> {
        if let [only] = shards {
            return Ok(in_time(until, || work(&self.db, *only))?.into_iter().collect());
        }
        let next = AtomicUsize::new(0);
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        // The main connection cannot leave this thread, so the threads borrow only these two.
        let (pool, paths) = (&self.pool, &self.paths);
        let run = || -> Result<Vec<T>> {
            let idle = pool.lock().unwrap_or_else(PoisonError::into_inner).pop();
            let db = idle.map_or_else(|| reader(paths), Ok)?;
            let mut out = Vec::new();
            while let Some(shard) = shards.get(next.fetch_add(1, Ordering::Relaxed)) {
                out.extend(in_time(until, || work(&db, *shard))?);
            }
            pool.lock().unwrap_or_else(PoisonError::into_inner).push(db);
            Ok(out)
        };
        let results: Mutex<Vec<Result<Vec<T>>>> = Mutex::default();
        std::thread::scope(|s| {
            for _ in 0..shards.len().min(THREADS).min(cores) {
                s.spawn(|| {
                    let one = run();
                    results.lock().unwrap_or_else(PoisonError::into_inner).push(one);
                });
            }
        });
        let results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok(results.into_iter().collect::<Result<Vec<_>>>()?.into_iter().flatten().collect())
    }

    /// Leaves only the messages of one project and those that belong to all.
    fn only_project(&self, filter: &mut Filter, project: &str) -> Result<()> {
        filter.add("s.project IN (?,?)", [project.to_owned().into(), GENERAL.to_owned().into()]);
        let mut query = self.db.prepare_cached(
            "SELECT n, first_id, last_id, last_id-first_id+1-count FROM sessions WHERE project IN (?,?) AND count>0",
        )?;
        let mut ids = self.db.prepare_cached("SELECT id FROM messages WHERE session=? ORDER BY id")?;
        let mut pieces: Vec<(i64, i64)> = Vec::new();
        let mut rows = query.query([project, GENERAL])?;
        while let Some(row) = rows.next()? {
            // Notes for all projects are spread over the whole archive: such a session is taken message by message.
            if row.get::<_, i64>(3)? > LOOSE {
                for id in ids.query_map([row.get::<_, i64>(0)?], |r| r.get(0))? {
                    let id = id?;
                    pieces.push((id, id));
                }
            } else {
                pieces.push((row.get(1)?, row.get(2)?));
            }
        }
        pieces.sort_unstable();
        let mut spans: Vec<(i64, i64)> = Vec::new();
        for (first, last) in pieces {
            match spans.last_mut() {
                Some(before) if first <= before.1 + 1 => before.1 = before.1.max(last),
                _ => spans.push((first, last)),
            }
        }
        filter.spans = Some(spans);
        Ok(())
    }

    /// The best matches of an FTS expression, best first.
    fn best(&self, expression: &str, filter: &Filter, limit: usize, until: Option<Instant>) -> Result<Vec<i64>> {
        let (low, high) = filter.range.unwrap_or((0, i64::MAX));
        let shards: Vec<Shard> = self.shards()?.into_iter().filter(|s| s.last >= low && s.first <= high).collect();
        let found = self.on_shards(&shards, until, |db, shard| {
            // One transaction for all of it: otherwise every row read below takes and drops a lock.
            let _reading = if db.is_autocommit() { Some(db.unchecked_transaction()?) } else { None };
            let n = shard.n;
            let mut query = db.prepare(&format!(
                // Two small indexes tell the roles that count more or less than others.
                "SELECT bm25(fts_{n}) * CASE
                   WHEN EXISTS(SELECT 1 FROM messages INDEXED BY messages_tools WHERE role=3 AND id=fts_{n}.rowid) THEN 0.6
                   ELSE coalesce((SELECT CASE role WHEN 6 THEN 2.0 ELSE 1.5 END FROM messages INDEXED BY messages_notes
                                  WHERE role>=6 AND role IN (6,7) AND id=fts_{n}.rowid), 1.0) END, rowid
                 FROM fts_{n} WHERE fts_{n} MATCH ? AND rowid BETWEEN ? AND ?"
            ))?;
            let rows = query.query_map(params![expression, low, high], |r| Ok((r.get(0)?, r.get(1)?)))?;
            first_allowed(db, rows.collect::<rusqlite::Result<Vec<_>>>()?, filter, limit)
        })?;
        let mut all: Vec<(f64, i64)> = found.into_iter().flatten().collect();
        all.sort_unstable_by(better);
        all.truncate(limit);
        Ok(all.into_iter().map(|(_, id)| id).collect())
    }

    /// Like [`Store::best`], but summaries repeat what was said: only the best one of each chat keeps its
    /// place, and together they take no more than their share. The others come last.
    fn best_varied(&self, expression: &str, filter: &Filter, limit: usize) -> Result<Vec<i64>> {
        let mut about = self.db.prepare_cached("SELECT role, session FROM messages WHERE id=?")?;
        let (mut first, mut repeats, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
        let share = (limit / SUMMARY_SHARE).max(1);
        for id in self.best(expression, filter, limit + SPARE, None)? {
            let (role, session): (i64, i64) = about.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let repeat = Role::from_code(role) == Role::Summary && (seen.len() >= share || !seen.insert(session));
            if repeat { repeats.push(id) } else { first.push(id) }
        }
        first.append(&mut repeats);
        first.truncate(limit);
        Ok(first)
    }

    pub(crate) fn hit(&self, id: i64) -> Result<Option<Hit>> {
        let row = self
            .db
            .prepare_cached(
                "SELECT m.ts, m.role, s.id, s.cwd FROM messages m JOIN sessions s ON s.n=m.session WHERE m.id=? AND m.size>0",
            )?
            .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .optional()?;
        let Some((ts, role, session, cwd)) = row else {
            return Ok(None);
        };
        Ok(Some(Hit { id, ts, role: Role::from_code(role), session, cwd, text: body(&self.db, id)? }))
    }

    /// First messages with every word. If those are too few, then messages that have another word for the
    /// same thing, then those that have a hardly known word in another spelling, and last those with any of
    /// the word stems.
    pub fn search(&self, query: &Query) -> Result<Matches> {
        let parts = Parts::read(&query.text);
        let mut words = parts.words.clone();
        for word in parts.phrases.iter().flatten() {
            if !words.contains(word) {
                words.push(word.clone());
            }
        }
        if words.is_empty() {
            return Err(refused("empty_query", "Give at least one word to search for."));
        }
        let mut filter = Filter::default();
        if let Some(session) = &query.session {
            let mut find = self
                .db
                .prepare_cached("SELECT n, first_id, last_id FROM sessions WHERE (id=?1 OR parent=?1) AND count>0")?;
            let rows =
                find.query_map([session], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?;
            let own = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            let (Some(low), Some(high)) = (own.iter().map(|r| r.1).min(), own.iter().map(|r| r.2).max()) else {
                return Ok(Matches { words, ..Matches::default() });
            };
            let numbers: Vec<String> = own.iter().map(|r| r.0.to_string()).collect();
            filter.add(&format!("m.session IN ({})", numbers.join(",")), []);
            filter.range = Some((low, high));
        } else if !query.everywhere {
            self.only_project(&mut filter, &self.project)?;
        }
        if let Some(days) = query.days.filter(|d| d.is_finite() && *d > 0.0) {
            filter.add("m.ts>=?", [(now() - (days * 86_400_000.0) as i64).into()]);
        }
        let limit = query.limit.max(1);
        let mut ids = self.best_varied(&parts.with(all_of(&parts.words)), &filter, limit)?;
        let (mut spellings, mut synonyms) = (Vec::new(), Vec::new());
        if ids.len() < limit && !parts.words.is_empty() {
            let mut unknown = Vec::new();
            for word in &parts.words {
                match synonyms::of(word) {
                    Some(others) => synonyms
                        .extend(others.into_iter().map(|o| Spelling { typed: word.clone(), meant: o.to_owned() })),
                    None => unknown.push(word.clone()),
                }
            }
            let mut widen = |expression: String| -> Result<bool> {
                let before = ids.len();
                if before < limit {
                    for id in self.best_varied(&parts.with(expression), &filter, limit)? {
                        if ids.len() < limit && !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
                Ok(ids.len() > before)
            };
            let helped = !synonyms.is_empty() && widen(all_meant(&parts.words, &[], &synonyms))?;
            // A word of the list is no slip of the pen.
            spellings = self.spellings(&unknown)?;
            let respelled = !spellings.is_empty() && widen(all_meant(&parts.words, &spellings, &synonyms))?;
            if !helped && !respelled {
                synonyms.clear();
            }
            let mut all = parts.words.clone();
            all.extend(spellings.iter().map(|s| s.meant.clone()));
            widen(loose(&all))?;
            words.extend(spellings.iter().chain(&synonyms).map(|s| s.meant.clone()));
        }
        let hits = ids.into_iter().filter_map(|id| self.hit(id).transpose()).collect::<Result<Vec<_>>>()?;
        Ok(Matches { words, spellings, synonyms, hits })
    }

    /// Other spellings of the words that hardly occur, the likeliest first.
    fn spellings(&self, words: &[String]) -> Result<Vec<Spelling>> {
        let mut doubtful: Vec<String> = words.iter().filter(|w| forgiven(w) > 0).cloned().collect();
        if doubtful.is_empty() {
            return Ok(Vec::new());
        }
        let until = Instant::now() + SPELL_TIME;
        let mut counts = self.how_common(&doubtful, until)?.into_iter();
        let mut known = Vec::new();
        doubtful.retain(|_| {
            let n = counts.next().unwrap_or(f64::MAX);
            if n <= RARE {
                known.push(n);
            }
            n <= RARE
        });
        // The full indexes share one list of words; the others are looked through one by one.
        let mut listed = self.db.prepare_cached("SELECT 1 FROM listed WHERE n=?")?;
        let mut unlisted = Vec::new();
        for shard in self.shards()? {
            if !listed.exists([shard.n])? {
                unlisted.push(shard);
            }
        }
        let mut out = Vec::new();
        for (word, own) in doubtful.iter().zip(known) {
            // One mistake after a right first letter is by far the most common, and quickest to look for.
            let passes = [(1, true), (1, false), (2, true)];
            for (wrong, same_start) in passes.into_iter().filter(|p| p.0 <= forgiven(word)) {
                let mut found = near(&self.db, Words::Shared, word, wrong, same_start, until)?;
                let more = self.on_shards(&unlisted, None, |db, shard| {
                    near(db, Words::Index(&format!("fts_{}", shard.n)), word, wrong, same_start, until)
                })?;
                found.extend(more.into_iter().flatten());
                found.sort_unstable();
                found.dedup_by(|a, b| a.1 == b.1);
                found.sort_by_key(|(d, w)| (*d, w.chars().count().abs_diff(word.chars().count())));
                found.truncate(24);
                // The list of words still has those of deleted messages; the count does not.
                let names: Vec<String> = found.iter().map(|f| f.1.clone()).collect();
                let counts = self.how_common(&names, until + SPELL_TIME)?;
                let mut good: Vec<(usize, f64, String)> = found
                    .into_iter()
                    .zip(counts)
                    .filter(|(_, n)| *n > 0.0 && *n >= own * COMMONER)
                    .map(|((d, w), n)| (d, n, w))
                    .collect();
                good.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
                let nearest = good.first().map(|g| g.0);
                good.retain(|g| Some(g.0) == nearest);
                good.truncate(SPELLINGS);
                if !good.is_empty() {
                    out.extend(good.into_iter().map(|g| Spelling { typed: word.clone(), meant: g.2 }));
                    break;
                }
            }
        }
        Ok(out)
    }

    /// In how many messages each word appears, roughly. Common words are counted in part.
    fn how_common(&self, words: &[String], until: Instant) -> Result<Vec<f64>> {
        let end: i64 = self.db.query_row("SELECT coalesce(max(id),0) FROM messages", [], |r| r.get(0))?;
        let shards = self.shards()?;
        let counts = self.on_shards(&shards, Some(until), |db, shard| {
            let sql = format!(
                "SELECT count(*), coalesce(max(rowid),0) FROM (SELECT rowid FROM fts_{} WHERE fts_{0} MATCH ? LIMIT {COUNTED})",
                shard.n
            );
            let mut query = db.prepare_cached(&sql)?;
            let mut out = Vec::with_capacity(words.len());
            for word in words {
                let (count, reached): (i64, i64) =
                    query.query_row([format!("\"{word}\"*")], |r| Ok((r.get(0)?, r.get(1)?)))?;
                let span = (shard.last.min(end) - shard.first).max(1) as f64;
                let seen = (reached - shard.first).max(1) as f64;
                out.push(if count < COUNTED { count as f64 } else { count as f64 * (span / seen).max(1.0) });
            }
            Ok(out)
        })?;
        Ok((0..words.len()).map(|i| counts.iter().map(|c| c[i]).sum()).collect())
    }

    /// After a compaction everything offered before is gone from Claude's view and may be offered again.
    pub fn clear_recalled(&self, session: &str) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM recalled WHERE session=?", [session])?;
            Ok(())
        })
    }

    /// Older messages that share most of the telling words of `prompt` and that Claude cannot see now.
    /// Each is offered once per session.
    pub fn recall(&self, session: &str, project: &str, prompt: &str) -> Result<Vec<(Hit, String)>> {
        let prompt = strip_reminders(prompt);
        let prompt = prompt.trim();
        if is_notice(prompt) || prompt.starts_with("<command-") || self.setting("recall_off")?.is_some() {
            return Ok(Vec::new());
        }
        let words: Vec<String> = terms(head(prompt, 4000), 400)
            .into_iter()
            .filter(|w| w.contains(' ') || (w.chars().count() > 3 && !STOP.split_whitespace().any(|s| s == w)))
            .collect();
        let mut stems = stems(&words);
        stems.truncate(16);
        // A short question says too little to find the right record, and a wrong one only costs tokens.
        if stems.len() < 3 {
            return Ok(Vec::new());
        }
        let until = Instant::now() + RECALL_TIME;
        // A rare word weighs more. One that never appears still counts against a match.
        let total: i64 = self.db.query_row("SELECT coalesce(max(id),0) FROM messages", [], |r| r.get(0))?;
        let common = self.how_common(&stems, until)?;
        let weight: HashMap<&str, f64> =
            stems.iter().zip(common).map(|(t, n)| (t.as_str(), (1.0 + total as f64 / n.max(1.0)).ln())).collect();
        let mut by_weight: Vec<&str> = stems.iter().map(String::as_str).collect();
        by_weight.sort_by(|a, b| weight[b].total_cmp(&weight[a]));
        let need = 0.6 * by_weight.iter().take(6).map(|t| weight[t]).sum::<f64>();
        let rare = &by_weight[..by_weight.len().min(3)];

        // Everything after the last summary is still in Claude's context; without one, the whole session is.
        let live: Option<(i64, i64)> = self
            .db
            .query_row("SELECT n, live_id FROM sessions WHERE id=?", [session], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (own, live) = live.unwrap_or((0, 0));
        let mut filter = Filter::default();
        // Summaries are left out: they repeat messages that are here themselves.
        filter.add("m.role IN (1,2,6,7) AND s.kind<>5", []);
        self.only_project(&mut filter, project)?;
        filter.add("s.id NOT IN ('brain:*', ?)", [format!("brain:{session}").into()]);
        filter.add("m.id NOT IN (SELECT id FROM ledger WHERE replaced>0)", []);
        filter.add("NOT (m.session=? AND m.id>=?)", [own.into(), live.into()]);
        filter.add("m.id NOT IN (SELECT id FROM recalled WHERE session=?)", [session.to_owned().into()]);
        // One of the rarest words together with any other: far fewer candidates than "any word".
        let pairs: Vec<String> = rare
            .iter()
            .map(|r| format!("(\"{r}\"* AND ({}))", any_of(by_weight.iter().copied().filter(|t| t != r))))
            .collect();
        let together = if stems.len() > 3 { 3 } else { 2 };
        let mut good = Vec::new();
        for id in self.best(&pairs.join(" OR "), &filter, 40, Some(until))? {
            let Some(hit) = self.hit(id)? else { continue };
            if let Some((score, at)) = fit(&hit.text, &weight, rare, need, together) {
                let piece = snippet_at(&hit.text, at, 220);
                good.push((score, hit, piece));
            }
        }
        good.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !good.is_empty() {
            // Not what Claude has in front of it already, and not the same thing twice.
            let mut seen: Vec<Runs> = self.known().into_iter().map(|(_, runs)| runs).collect();
            seen.push(Runs::of(prompt));
            let mut kept = 0;
            good.retain(|(_, _, piece)| {
                let own = Runs::of(piece);
                let new = kept < RECALLED && seen.iter().all(|s| own.within(s) < 0.3);
                if new {
                    kept += 1;
                    seen.push(own);
                }
                new
            });
        }
        if good.is_empty() {
            return Ok(Vec::new()); // nothing to note, so no need to wait for the right to write
        }
        let noted = self.write(|tx| {
            for (_, hit, _) in &good {
                tx.execute("INSERT OR IGNORE INTO recalled VALUES(?,?)", params![session, hit.id])?;
            }
            Ok(())
        });
        if let Err(e) = noted {
            eprintln!("antimatter: could not note what was recalled: {e}"); // worst case: offered twice
        }
        let given: Vec<_> = good.iter().map(|(_, hit, piece)| (hit.session.as_str(), piece.chars().count())).collect();
        self.note_served(&given);
        Ok(good.into_iter().map(|(_, hit, piece)| (hit, piece)).collect())
    }
}

/// The most old records offered with one request.
const RECALLED: usize = 2;

/// How well the best 600 letters of `text` cover the words, and where they start.
/// `None` unless `together` words, one of them rare, stand close together: a long text matches anything.
fn fit(text: &str, weight: &HashMap<&str, f64>, rare: &[&str], need: f64, together: usize) -> Option<(f64, usize)> {
    const NEAR: usize = 600;
    let (low, from) = fold_mapped(text);
    let mut at: Vec<(usize, &str)> = Vec::new();
    for word in weight.keys() {
        let starts = memchr::memmem::find_iter(low.as_bytes(), word.as_bytes());
        at.extend(starts.filter(|i| !low[..*i].ends_with(char::is_alphanumeric)).map(|i| (i, *word)));
    }
    at.sort_unstable();
    let (mut counts, mut sum, mut end) = (HashMap::<&str, usize>::new(), 0.0, 0);
    let mut best: Option<(f64, usize)> = None;
    for (start, word) in &at {
        while let Some((i, w)) = at.get(end).filter(|(i, _)| i - start < NEAR) {
            let _ = i;
            let n = counts.entry(w).or_default();
            if *n == 0 {
                sum += weight[w];
            }
            *n += 1;
            end += 1;
        }
        let here = |w: &&str| counts.get(*w).is_some_and(|n| *n > 0);
        let words = if low.len() > LONG { 3 } else { together };
        let enough = sum >= need && counts.values().filter(|n| **n > 0).count() >= words && rare.iter().any(here);
        if enough && best.is_none_or(|b| sum > b.0 + 1e-9) {
            best = Some((sum, from[*start] as usize));
        }
        if let Some(n) = counts.get_mut(word) {
            *n -= 1;
            if *n == 0 {
                sum -= weight[word];
            }
        }
    }
    best
}

/// Folded words too common in Turkish or English to say what a request is about.
pub(crate) const STOP: &str = "acaba bugun dun yarin olacak olur musun nasildi neydi nedir lutfen tesekkurler guzel olmus ama \
ancak artik aslinda bana bazi belki beni benim bile bir biraz birsey bunu bunun boyle cok cunku daha degil diye dosya \
eger evet falan fazla gibi hangi hepsi hersey icin icine ile ilgili kadar kendi lazim mesela misin nasil neden nerede \
olan olarak oldu oldugu olsun onun orada sana sadece seni senin simdi sonra soyle sunu tamam tekrar uzerine varsa veya \
yani yapar yapalim yapmak yaptin yeni zaman about after also before could from have into just like make more need please \
should some than that their them then there these they this what when where which will with would your";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_minus_signs_are_read() {
        let list = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let parts = Parts::read("train \"platform nine\" -bus -“night train”");
        assert_eq!(parts.words, ["train"]);
        assert_eq!(parts.phrases, [list(&["platform", "nine"])]);
        assert_eq!(parts.unwanted, [list(&["bus"]), list(&["night", "train"])]);
        // Commands, hyphens, a quote without an end and a lone unwanted word are plain words.
        for (text, words) in [
            ("clippy -D warnings --release", vec!["clippy", "d", "warnings", "release"]),
            ("two-part word", vec!["two", "part", "word"]),
            ("5\" screen", vec!["5", "screen"]),
            ("\"open", vec!["open"]),
            ("-only", vec!["only"]),
        ] {
            assert_eq!(Parts::read(text), Parts { words: list(&words), ..Parts::default() }, "{text}");
        }
    }

    #[test]
    fn a_query_stops_when_its_time_is_up() {
        let mut db = Connection::open_in_memory().unwrap();
        watch_time(&mut db).unwrap();
        let count = |n: i64| {
            let sql = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM c WHERE x<?) SELECT count(*) FROM c";
            Ok(db.query_row(sql, [n], |r| r.get::<_, i64>(0))?)
        };
        let start = Instant::now();
        let slow = in_time(Some(start + Duration::from_millis(50)), || count(1_000_000_000_000));
        assert!(slow.unwrap().is_none() && start.elapsed() < Duration::from_secs(20));
        assert_eq!(in_time(None, || count(50_000)).unwrap(), Some(50_000)); // no limit is left behind
    }
}
