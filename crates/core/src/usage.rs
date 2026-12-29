// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the chats cost in tokens, and how much the memory spared.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, TimeZone};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::ingest::{next_piece, read_line};
use crate::store::{Store, is_busy, setting};
use crate::text::{now, parse_time};

/// A chat counts as spared up to one full context window (200,000 tokens of four characters): nobody
/// could have read more of it at once.
const WINDOW: i64 = 800_000;
const QUARTER: i64 = 15 * 60 * 1000;
const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tokens {
    pub input: i64,
    pub output: i64,
    /// Put into the prompt cache.
    pub written: i64,
    /// Read from the prompt cache.
    pub read: i64,
}

impl Tokens {
    pub fn all(self) -> i64 {
        self.input + self.output + self.written + self.read
    }

    pub(crate) fn add(&mut self, more: Self) {
        self.input += more.input;
        self.output += more.output;
        self.written += more.written;
        self.read += more.read;
    }
}

#[derive(Debug, Serialize)]
pub struct ProjectUse {
    pub cwd: String,
    pub scratch: bool,
    pub chats: usize,
    pub tokens: Tokens,
}

#[derive(Debug, Serialize)]
pub struct DayUse {
    /// Local midnight.
    pub day: i64,
    pub tokens: Tokens,
}

/// In characters.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Memory {
    /// What the memory brought into chats.
    pub given: i64,
    /// How long the chats are that it came from, each counted once a day and up to one window.
    pub whole: i64,
    pub times: i64,
}

#[derive(Debug, Serialize)]
pub struct Usage {
    /// Whether every transcript has been read.
    pub complete: bool,
    pub total: Tokens,
    pub chats: usize,
    /// The most expensive first.
    pub projects: Vec<ProjectUse>,
    /// Every day from the first one with any use, without gaps.
    pub days: Vec<DayUse>,
    pub memory: Memory,
}

/// The first moment of a day.
pub(crate) fn midnight(day: NaiveDate) -> i64 {
    // Where clocks change at midnight that hour does not exist; the day then starts an hour later.
    (0..3)
        .filter_map(|h| Local.from_local_datetime(&day.and_hms_opt(h, 0, 0)?).earliest())
        .next()
        .map_or(0, |t| t.timestamp_millis())
}

pub(crate) fn day_of(ts: i64) -> NaiveDate {
    Local.timestamp_millis_opt(ts).single().map_or(NaiveDate::MIN, |t| t.date_naive())
}

struct Answer {
    id: String,
    session: String,
    ts: i64,
    model: String,
    tokens: Tokens,
}

fn read_answer(line: &[u8]) -> Option<Answer> {
    memchr::memmem::find(line, b"\"usage\"")?;
    let rec = read_line(line)?;
    let message = &rec["message"];
    let usage = &message["usage"];
    let model = message["model"].as_str().unwrap_or_default();
    if rec["type"] != "assistant" || !usage.is_object() || model == "<synthetic>" {
        return None;
    }
    // Capped, so that a damaged number cannot make the sums overflow.
    let count = |key: &str| usage[key].as_i64().unwrap_or(0).clamp(0, 1_000_000_000);
    let tokens = Tokens {
        input: count("input_tokens"),
        output: count("output_tokens"),
        written: count("cache_creation_input_tokens"),
        read: count("cache_read_input_tokens"),
    };
    Some(Answer {
        id: message["id"].as_str().filter(|s| !s.is_empty())?.to_owned(),
        session: rec["sessionId"].as_str().filter(|s| !s.is_empty())?.to_owned(),
        ts: rec["timestamp"].as_str().map_or(0, parse_time),
        model: model.to_owned(),
        tokens,
    })
}

impl Store {
    /// Counts the tokens in the next piece of a transcript. Returns whether there is more.
    fn usage_batch(&self, path: &Path) -> Result<bool> {
        let key = path.to_string_lossy();
        let known = |db: &Connection| {
            db.prepare_cached("SELECT offset, tail FROM usage_files WHERE path=?")?
                .query_row([&key], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)?)))
                .optional()
        };
        let before = known(&self.db)?;
        let Some(piece) = next_piece(path, before)? else { return Ok(false) };
        let answers: Vec<Answer> = piece.data.split(|b| *b == b'\n').filter_map(read_answer).collect();
        self.write(|tx| {
            if known(tx)? != before || Self::is_held(tx)? {
                return Ok(());
            }
            for a in &answers {
                if setting(tx, &format!("skip:{}", a.session))?.is_some() {
                    continue;
                }
                // One answer stands in several lines, the later ones with higher counts. A forked chat
                // repeats the answers of the first one.
                tx.prepare_cached(
                    "INSERT INTO usage(id, session, ts, model, input, output, written, read) VALUES(?,?,?,?,?,?,?,?)
                     ON CONFLICT(id) DO UPDATE SET input=max(input, excluded.input), output=max(output, excluded.output),
                       written=max(written, excluded.written), read=max(read, excluded.read)",
                )?
                .execute(params![
                    a.id,
                    a.session,
                    a.ts,
                    a.model,
                    a.tokens.input,
                    a.tokens.output,
                    a.tokens.written,
                    a.tokens.read
                ])?;
            }
            tx.prepare_cached(
                "INSERT INTO usage_files VALUES(?,?,?)
                 ON CONFLICT(path) DO UPDATE SET offset=excluded.offset, tail=excluded.tail",
            )?
            .execute(params![key, piece.reached as i64, piece.tail])?;
            Ok(())
        })?;
        Ok(piece.more)
    }

    fn uncounted(&self) -> Result<Vec<std::path::PathBuf>> {
        self.unread("SELECT path, offset FROM usage_files")
    }

    /// Counts the tokens of new answers. Returns false when the time ran out.
    pub fn read_usage(&self, budget: Duration) -> Result<bool> {
        let start = Instant::now();
        if Self::is_held(&self.db)? {
            return Ok(true);
        }
        for path in self.uncounted()? {
            loop {
                if start.elapsed() > budget {
                    return Ok(false);
                }
                match self.usage_batch(&path) {
                    Ok(true) => std::thread::sleep(Duration::from_millis(1)), // lets waiting writers in
                    Ok(false) => break,
                    Err(Error::Sql(e)) if is_busy(&e) => return Err(e.into()),
                    Err(e) => {
                        eprintln!("antimatter: could not count {}: {e}", path.display());
                        break;
                    }
                }
            }
        }
        Ok(true)
    }

    /// Tokens per session and quarter of an hour, which every time zone's days are made of.
    pub(crate) fn spent(&self, from: i64, to: i64) -> Result<Vec<(String, i64, Tokens)>> {
        let mut rows = self.db.prepare(&format!(
            "SELECT session, ts/{QUARTER}*{QUARTER}, sum(input), sum(output), sum(written), sum(read)
             FROM usage WHERE ts>=?1 AND ts<?2 GROUP BY 1, 2"
        ))?;
        let rows = rows.query_map([from, to], |r| {
            let tokens = Tokens { input: r.get(2)?, output: r.get(3)?, written: r.get(4)?, read: r.get(5)? };
            Ok((r.get(0)?, r.get(1)?, tokens))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The last `days` days, today included.
    pub fn usage(&self, days: u32) -> Result<Usage> {
        // An open transcript always has a little more; one that was never read is another matter.
        let complete = self.read_usage(Duration::from_secs(3))?;
        let today = day_of(now());
        let first = today - chrono::Days::new(u64::from(days.clamp(1, 3650)) - 1);
        let from = midnight(first);
        let mut places: HashMap<String, (String, String)> = HashMap::new();
        let mut place = self.db.prepare("SELECT project, cwd FROM sessions WHERE id=?")?;
        let mut projects: HashMap<String, (ProjectUse, HashSet<String>)> = HashMap::new();
        let mut by_day: BTreeMap<NaiveDate, Tokens> = BTreeMap::new();
        let mut total = Tokens::default();
        for (session, ts, tokens) in self.spent(from, i64::MAX)? {
            if !places.contains_key(&session) {
                let found = place.query_row([&session], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
                places.insert(session.clone(), found.unwrap_or_default());
            }
            let (project, cwd) = &places[&session];
            let (sum, chats) = projects.entry(project.clone()).or_insert_with(|| {
                let scratch = project == crate::paths::SCRATCH;
                (ProjectUse { cwd: cwd.clone(), scratch, chats: 0, tokens: Tokens::default() }, HashSet::new())
            });
            sum.tokens.add(tokens);
            chats.insert(session);
            by_day.entry(day_of(ts)).or_default().add(tokens);
            total.add(tokens);
        }
        let mut projects: Vec<ProjectUse> =
            projects.into_values().map(|(p, chats)| ProjectUse { chats: chats.len(), ..p }).collect();
        projects.sort_by_key(|p| std::cmp::Reverse(p.tokens.all()));
        let days = by_day.keys().next().map_or(Vec::new(), |&start| {
            start
                .iter_days()
                .take_while(|d| *d <= today)
                .map(|d| DayUse { day: midnight(d), tokens: by_day.get(&d).copied().unwrap_or_default() })
                .collect()
        });
        let memory = self.db.query_row(
            "SELECT coalesce(sum(given),0), coalesce(sum(whole),0), coalesce(sum(times),0) FROM served WHERE day>=?",
            [from],
            |r| Ok(Memory { given: r.get(0)?, whole: r.get(1)?, times: r.get(2)? }),
        )?;
        Ok(Usage { complete, total, chats: places.len(), projects, days, memory })
    }

    /// Notes that the memory brought so many characters of these sessions into a chat. Only a statistic:
    /// when it cannot be written now, it is left out.
    pub fn note_served(&self, pieces: &[(&str, usize)]) {
        if pieces.is_empty() {
            return;
        }
        let day = midnight(day_of(now()));
        let noted = self.write(|tx| {
            for (session, given) in pieces {
                // A note or a brain spares nothing by itself: it is given as it is.
                tx.execute(
                    "INSERT INTO served(day, session, given, whole, times)
                     SELECT ?1, id, ?3, CASE WHEN kind IN (1,2,5) THEN max(?3, min(chars, ?4)) ELSE ?3 END, 1
                     FROM sessions WHERE id=?2
                     ON CONFLICT DO UPDATE SET given=given+?3, times=times+1,
                       whole=CASE WHEN excluded.whole=?3 THEN whole+?3 ELSE max(whole, excluded.whole) END",
                    params![day, session, *given as i64, WINDOW],
                )?;
            }
            Ok(())
        });
        if let Err(e) = noted {
            eprintln!("antimatter: could not note what the memory gave: {e}");
        }
    }

    /// Statistics older than two years go.
    pub(crate) fn trim_served(&self) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM served WHERE day<?", [now() - 730 * DAY])?;
            Ok(())
        })
    }
}
