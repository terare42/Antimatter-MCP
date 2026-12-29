// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lessons from errors and decisions with their reasons. Each is a note with labelled lines, so that
//! it is searched, changed and deleted like one; the table `ledger` adds what a note cannot say.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::brain::{add_note, tidy_text};
use crate::error::{Result, refused};
use crate::paths::SCRATCH;
use crate::search::STOP;
use crate::store::{GENERAL, Store, unpack};
use crate::text::{clip, fold, head, one_line, stem};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Lesson = 1,
    Decision = 2,
}

impl EntryKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lesson => "lesson",
            Self::Decision => "decision",
        }
    }

    fn labels(self) -> [&'static str; 3] {
        match self {
            Self::Lesson => ["Error", "Cause", "Fix"],
            Self::Decision => ["Decision", "", "Reason"],
        }
    }
}

/// The message a decision came from.
#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub id: i64,
    pub ts: i64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub ts: i64,
    pub kind: EntryKind,
    /// The error, or the decision.
    pub what: String,
    /// Of an error. Empty for a decision.
    pub cause: String,
    /// How the error was solved, or the reason of the decision.
    pub why: String,
    pub everywhere: bool,
    pub cwd: String,
    pub scratch: bool,
    pub source: Option<Source>,
    /// The entry that took the place of this one.
    pub replaced: Option<i64>,
}

#[derive(Debug, Default)]
pub struct NewDecision<'a> {
    pub decision: &'a str,
    pub reason: &'a str,
    pub everywhere: bool,
    /// The chat in which it was made.
    pub session: Option<&'a str>,
    /// The message in which it was made; without it, the last request of the chat.
    pub source: Option<i64>,
    /// The decision that no longer holds.
    pub replaces: Option<i64>,
    /// Stand next to similar decisions.
    pub keep_both: bool,
}

#[derive(Debug)]
pub enum Decided {
    Saved(Entry),
    /// Nothing was saved, because these decisions may say otherwise.
    Conflict(Vec<Entry>),
}

/// The words that tell what a text is about, without their endings.
pub(crate) fn topic(text: &str) -> HashSet<String> {
    let low = fold(head(text, 6000));
    low.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2 && !w.bytes().all(|b| b.is_ascii_digit()))
        .filter(|w| !STOP.split_whitespace().any(|s| s == *w))
        .map(|w| stem(w).to_owned())
        .collect()
}

fn compose(kind: EntryKind, what: &str, cause: &str, why: &str) -> Result<String> {
    let [a, b, c] = kind.labels();
    // The first two are kept on one line each, so that the next label is always found again.
    let (what, cause) = (one_line(what), one_line(cause));
    if what.is_empty() || why.trim().is_empty() {
        return Err(refused("empty_note", format!("Both \"{}\" and \"{}\" are needed.", fold(a), fold(c))));
    }
    let middle = if b.is_empty() || cause.is_empty() { String::new() } else { format!("{b}: {cause}\n") };
    Ok(tidy_text(&format!("{a}: {what}\n{middle}{c}: {}", why.trim())))
}

/// The three parts of an entry. The user may have changed the text, so a missing label is no error.
fn split(kind: EntryKind, text: &str) -> (String, String, String) {
    let [a, b, c] = kind.labels();
    fn after<'t>(line: &'t str, label: &str) -> Option<&'t str> {
        if label.is_empty() { None } else { line.strip_prefix(label)?.strip_prefix(':').map(str::trim_start) }
    }
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let what = after(first, a).unwrap_or(first).to_owned();
    let (cause, rest) = match rest.split_once('\n') {
        Some((line, more)) if after(line, b).is_some() => (after(line, b).unwrap_or_default().to_owned(), more),
        _ => (String::new(), rest),
    };
    (what, cause, after(rest, c).unwrap_or(rest).trim().to_owned())
}

impl Store {
    fn entries_where(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<Entry>> {
        let mut query = self.db.prepare_cached(&format!(
            "SELECT m.id, m.ts, l.kind, b.text, s.project, s.cwd, l.source, l.replaced
             FROM ledger l JOIN messages m ON m.id=l.id JOIN bodies b ON b.id=l.id JOIN sessions s ON s.n=m.session
             WHERE m.size>0 AND {filter} ORDER BY l.id DESC"
        ))?;
        let rows = query.query_map(values, |r| {
            let kind = if r.get::<_, i64>(2)? == 1 { EntryKind::Lesson } else { EntryKind::Decision };
            let (what, cause, why) = split(kind, &unpack(r.get_ref(3)?)?);
            let project: String = r.get(4)?;
            let source: i64 = r.get(6)?;
            let entry = Entry {
                id: r.get(0)?,
                ts: r.get(1)?,
                kind,
                what,
                cause,
                why,
                everywhere: project == GENERAL,
                scratch: project == SCRATCH,
                cwd: r.get(5)?,
                source: None,
                replaced: Some(r.get(7)?).filter(|id| *id > 0),
            };
            Ok((entry, source))
        })?;
        let mut found = Vec::new();
        for row in rows {
            let (mut entry, source) = row?;
            if source > 0 {
                entry.source = self.source(source)?;
            }
            found.push(entry);
        }
        Ok(found)
    }

    fn source(&self, id: i64) -> Result<Option<Source>> {
        let found = self
            .db
            .prepare_cached("SELECT m.ts, b.text FROM messages m JOIN bodies b ON b.id=m.id WHERE m.id=? AND m.size>0")?
            .query_row([id], |r| Ok(Source { id, ts: r.get(0)?, text: unpack(r.get_ref(1)?)? }))
            .optional()?;
        Ok(found.map(|s| Source { text: clip(&one_line(&s.text), 300).into_owned(), ..s }))
    }

    fn entry(&self, id: i64) -> Result<Entry> {
        self.entries_where("l.id=?", [id])?
            .pop()
            .ok_or_else(|| refused("note_gone", format!("There is no lesson or decision #{id}.")))
    }

    /// Lessons and decisions, newest first, or with `query` those that share most words with it. Limited
    /// to what `project` sees.
    pub fn ledger(
        &self,
        kind: Option<EntryKind>,
        project: Option<&str>,
        query: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Entry>> {
        let mut found = self.entries_where(
            "(?1 IS NULL OR l.kind=?1) AND (?2 IS NULL OR s.project IN (?2, ?3))",
            params![kind.map(|k| k as i64), project, GENERAL],
        )?;
        let wanted = query.map(topic).unwrap_or_default();
        if !wanted.is_empty() {
            let shared = |e: &Entry| topic(&format!("{} {} {}", e.what, e.cause, e.why)).intersection(&wanted).count();
            let mut ranked: Vec<(usize, Entry)> = found.into_iter().map(|e| (shared(&e), e)).collect();
            ranked.retain(|(n, _)| *n > 0);
            ranked.sort_by_key(|(n, e)| std::cmp::Reverse((e.replaced.is_none(), *n)));
            found = ranked.into_iter().map(|(_, e)| e).collect();
        }
        found.truncate(limit);
        Ok(found)
    }

    /// Entries of a period, newest first.
    pub(crate) fn ledger_between(&self, from: i64, to: i64) -> Result<Vec<Entry>> {
        self.entries_where("m.ts>=? AND m.ts<?", [from, to])
    }

    /// Keeps how an error was solved, for every project. A newer lesson about the same error takes the
    /// place of the older one.
    pub fn learn(&self, error: &str, cause: &str, fix: &str) -> Result<Entry> {
        let text = compose(EntryKind::Lesson, clip(error, 1500).as_ref(), cause, fix)?;
        let about = topic(&split(EntryKind::Lesson, &text).0);
        let old: Vec<i64> = self
            .entries_where("l.kind=1 AND l.replaced=0", [])?
            .iter()
            .filter(|e| !about.is_empty() && topic(&e.what) == about)
            .map(|e| e.id)
            .collect();
        let id = self.write(|tx| {
            let id = add_note(tx, self, &text, true)?;
            tx.execute("INSERT INTO ledger(id, kind) VALUES(?, 1)", [id])?;
            for old in &old {
                tx.execute("UPDATE ledger SET replaced=? WHERE id=?", [id, *old])?;
            }
            Ok(id)
        })?;
        self.entry(id)
    }

    /// Lessons that fit an error which just happened, best first. Each is offered once per session.
    pub fn lessons_for(&self, session: &str, error: &str) -> Result<Vec<Entry>> {
        if self.setting("recall_off")?.is_some() {
            return Ok(Vec::new());
        }
        let here = topic(error);
        let mut good: Vec<(usize, Entry)> = self
            .entries_where(
                "l.kind=1 AND l.replaced=0 AND l.id NOT IN (SELECT id FROM recalled WHERE session=?)",
                [session],
            )?
            .into_iter()
            .filter_map(|e| {
                let words = topic(&e.what);
                let shared = words.intersection(&here).count();
                // Three words in common, or all of them where the error has only two.
                let enough = shared >= 3 || (shared == 2 && words.len() == 2);
                (enough && shared * 5 >= words.len() * 3).then_some((shared, e))
            })
            .collect();
        good.sort_by_key(|(n, e)| std::cmp::Reverse((*n, e.id)));
        good.truncate(2);
        if !good.is_empty() {
            self.write(|tx| {
                for (_, e) in &good {
                    tx.execute("INSERT OR IGNORE INTO recalled VALUES(?,?)", params![session, e.id])?;
                }
                Ok(())
            })?;
        }
        Ok(good.into_iter().map(|(_, e)| e).collect())
    }

    /// Standing decisions about the same thing, that hold in this project.
    fn similar(&self, decision: &str) -> Result<Vec<Entry>> {
        let about = topic(decision);
        let mut found: Vec<(usize, Entry)> = self
            .entries_where("l.kind=2 AND l.replaced=0 AND s.project IN (?, ?)", [self.project.as_str(), GENERAL])?
            .into_iter()
            .filter_map(|e| {
                let words = topic(&e.what);
                let shared = words.intersection(&about).count();
                (shared >= 2 && shared * 2 >= words.len().min(about.len())).then_some((shared, e))
            })
            .collect();
        found.sort_by_key(|(n, e)| std::cmp::Reverse((*n, e.id)));
        found.truncate(3);
        Ok(found.into_iter().map(|(_, e)| e).collect())
    }

    /// The last request in a chat, or in the newest chat of this project.
    fn last_request(&self, session: Option<&str>) -> Result<Option<i64>> {
        let chat: Option<i64> = match session {
            Some(id) => self.db.query_row("SELECT n FROM sessions WHERE id=?", [id], |r| r.get(0)).optional()?,
            None => self
                .db
                .query_row(
                    "SELECT n FROM sessions WHERE kind=1 AND project=? ORDER BY last_ts DESC LIMIT 1",
                    [&self.project],
                    |r| r.get(0),
                )
                .optional()?,
        };
        let Some(chat) = chat else { return Ok(None) };
        let found = self.db.query_row(
            "SELECT id FROM messages WHERE session=? AND role=1 AND size>0 ORDER BY id DESC LIMIT 1",
            [chat],
            |r| r.get(0),
        );
        Ok(found.optional()?)
    }

    /// Keeps a decision, unless a standing one may say otherwise: then that one is returned instead.
    pub fn decide(&self, new: &NewDecision) -> Result<Decided> {
        let text = compose(EntryKind::Decision, new.decision, "", new.reason)?;
        if let Some(old) = new.replaces
            && self.entry(old)?.kind != EntryKind::Decision
        {
            return Err(refused("note_gone", format!("#{old} is not a decision.")));
        }
        if !new.keep_both {
            let mut similar = self.similar(new.decision)?;
            similar.retain(|e| Some(e.id) != new.replaces);
            if !similar.is_empty() {
                return Ok(Decided::Conflict(similar));
            }
        }
        let source = match new.source {
            Some(id) if self.source(id)?.is_some() => Some(id),
            Some(id) => return Err(refused("unknown_message", format!("There is no message #{id}."))),
            None => self.last_request(new.session)?,
        };
        let id = self.write(|tx| {
            let id = add_note(tx, self, &text, new.everywhere)?;
            tx.execute("INSERT INTO ledger(id, kind, source) VALUES(?, 2, ?)", [id, source.unwrap_or(0)])?;
            if let Some(old) = new.replaces {
                tx.execute("UPDATE ledger SET replaced=? WHERE id=?", [id, old])?;
            }
            Ok(id)
        })?;
        Ok(Decided::Saved(self.entry(id)?))
    }

    /// Which of these messages are lessons or decisions.
    pub fn kinds_of(&self, ids: &[i64]) -> Result<BTreeMap<i64, EntryKind>> {
        let mut kind = self.db.prepare_cached("SELECT kind FROM ledger WHERE id=?")?;
        let mut found = BTreeMap::new();
        for id in ids {
            if let Some(k) = kind.query_row([id], |r| r.get::<_, i64>(0)).optional()? {
                found.insert(*id, if k == 1 { EntryKind::Lesson } else { EntryKind::Decision });
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_read_back_as_it_was_written() {
        let text = compose(EntryKind::Lesson, "a\nCause: b", "c\nFix: d", "e\nf").unwrap();
        assert_eq!(split(EntryKind::Lesson, &text), ("a Cause: b".into(), "c Fix: d".into(), "e\nf".into()));
        let text = compose(EntryKind::Decision, "a", "", "Cause: b").unwrap();
        assert_eq!(split(EntryKind::Decision, &text), ("a".into(), String::new(), "Cause: b".into()));
        assert_eq!(split(EntryKind::Lesson, "changed by hand").0, "changed by hand");
    }
}
