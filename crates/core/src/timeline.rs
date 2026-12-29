// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What was done on which day.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Days, NaiveDate};
use rusqlite::params;
use serde::Serialize;

use crate::error::{Result, refused};
use crate::ledger::{Entry, EntryKind};
use crate::store::Store;
use crate::text::{clip, now, one_line};
use crate::usage::{Tokens, day_of, midnight};
use crate::view::chat_title;

/// Requests of a chat that are shown per day, and files.
const SHOWN: usize = 4;
const FILES: usize = 8;

#[derive(Clone, Debug, Serialize)]
pub struct Asked {
    pub id: i64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DayChat {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub scratch: bool,
    /// The first and last request of the day.
    pub first: i64,
    pub last: i64,
    pub requests: usize,
    pub asked: Vec<Asked>,
    /// Files whose last change in this chat was on this day.
    pub files: Vec<String>,
    pub file_count: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Day {
    /// Local midnight.
    pub day: i64,
    pub date: String,
    pub chats: Vec<DayChat>,
    pub decisions: Vec<Entry>,
    pub lessons: Vec<Entry>,
    pub tokens: Tokens,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Totals {
    pub chats: usize,
    pub requests: usize,
    pub files: usize,
    pub decisions: usize,
    pub lessons: usize,
    pub tokens: Tokens,
    /// The folder with the most requests.
    pub busiest: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Timeline {
    pub from: i64,
    /// The first moment after the period.
    pub to: i64,
    /// Newest first; days on which nothing happened are left out.
    pub days: Vec<Day>,
    pub total: Totals,
}

/// Reads YYYY-MM-DD.
pub fn read_date(text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
        .map_err(|_| refused("bad_date", format!("\"{text}\" is not a date like 2026-12-31.")))
}

pub fn today() -> NaiveDate {
    day_of(now())
}

impl Store {
    /// `days` days beginning with `first`.
    pub fn timeline(&self, first: NaiveDate, days: u32) -> Result<Timeline> {
        let bad = || refused("bad_date", "This date is out of range.");
        let end = first.checked_add_days(Days::new(u64::from(days.clamp(1, 31)))).ok_or_else(bad)?;
        let (from, to) = (midnight(first), midnight(end));
        let mut by_day: BTreeMap<NaiveDate, Day> = BTreeMap::new();
        let mut total = Totals::default();
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut chats: HashSet<i64> = HashSet::new();

        let mut query = self.db.prepare_cached(
            "SELECT s.n, s.id, s.cwd, s.project, t.title, s.asked, m.id, m.ts
             FROM sessions s JOIN messages m ON m.session=s.n LEFT JOIN titles t ON t.session=s.id
             WHERE s.kind=1 AND s.count>0 AND s.asked IS NOT NULL AND s.first_ts<?2 AND s.last_ts>=?1
               AND m.role=1 AND m.size>0 AND m.ts>=?1 AND m.ts<?2 ORDER BY m.ts, m.id",
        )?;
        let mut at: HashMap<(NaiveDate, i64), usize> = HashMap::new();
        let mut rows = query.query(params![from, to])?;
        while let Some(r) = rows.next()? {
            let (n, id, ts): (i64, i64, i64) = (r.get(0)?, r.get(6)?, r.get(7)?);
            let date = day_of(ts);
            let day = by_day.entry(date).or_default();
            let place = match at.get(&(date, n)) {
                Some(place) => *place,
                None => {
                    day.chats.push(DayChat {
                        id: r.get(1)?,
                        title: chat_title(r.get(4)?, r.get_ref(5)?.as_str().unwrap_or_default()),
                        cwd: r.get(2)?,
                        scratch: r.get::<_, String>(3)? == crate::paths::SCRATCH,
                        first: ts,
                        last: ts,
                        requests: 0,
                        asked: Vec::new(),
                        files: Vec::new(),
                        file_count: 0,
                    });
                    at.insert((date, n), day.chats.len() - 1);
                    day.chats.len() - 1
                }
            };
            let chat = &mut day.chats[place];
            chat.requests += 1;
            chat.last = ts;
            if chat.asked.len() < SHOWN {
                let text = one_line(&self.text_of(id)?);
                chat.asked.push(Asked { id, text: clip(&text, 160).into_owned() });
            }
            chats.insert(n);
            total.requests += 1;
            *places.entry(chat.cwd.clone()).or_default() += 1;
        }

        let mut touched = self.db.prepare_cached(
            "SELECT t.path, m.ts FROM touched t JOIN messages m ON m.id=t.id
             WHERE t.session=?1 AND m.ts>=?2 AND m.ts<?3 ORDER BY t.id DESC",
        )?;
        let mut files: HashSet<String> = HashSet::new();
        for n in &chats {
            let mut rows = touched.query(params![n, from, to])?;
            while let Some(r) = rows.next()? {
                let (path, ts): (String, i64) = (r.get(0)?, r.get(1)?);
                let date = day_of(ts);
                // Work that ran past midnight belongs to a day without a request of its own.
                if let Some(place) = at.get(&(date, *n))
                    && let Some(chat) = by_day.get_mut(&date).and_then(|d| d.chats.get_mut(*place))
                {
                    chat.file_count += 1;
                    if chat.files.len() < FILES {
                        chat.files.push(path.clone());
                    }
                }
                files.insert(path);
            }
        }

        for entry in self.ledger_between(from, to)? {
            let day = by_day.entry(day_of(entry.ts)).or_default();
            match entry.kind {
                EntryKind::Decision => {
                    total.decisions += 1;
                    day.decisions.push(entry);
                }
                EntryKind::Lesson => {
                    total.lessons += 1;
                    day.lessons.push(entry);
                }
            }
        }
        for (_, ts, tokens) in self.spent(from, to)? {
            by_day.entry(day_of(ts)).or_default().tokens.add(tokens);
            total.tokens.add(tokens);
        }

        total.chats = chats.len();
        total.files = files.len();
        total.busiest = places.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(cwd, _)| cwd);
        let days = by_day
            .into_iter()
            .rev()
            .map(|(date, day)| Day { day: midnight(date), date: date.to_string(), ..day })
            .collect();
        Ok(Timeline { from, to, days, total })
    }
}
