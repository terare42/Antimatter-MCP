// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding the word that was meant when the one given is not in the index.
//!
//! The index keeps its words sorted. They are walked like a tree: as soon as the letters read so far are
//! too far from the word, every word that begins with them is passed over in one step. So the time depends
//! on the number of different words nearby and not on the size of the archive.

use std::time::Instant;

use rusqlite::{Connection, OptionalExtension};

use crate::error::Result;

/// Longer than any word someone types; such strings are codes and have no right spelling.
const LONGEST: usize = 32;

/// How many wrong letters are forgiven. Short words have too many neighbours to guess.
pub(crate) fn forgiven(word: &str) -> usize {
    match word.chars().count() {
        _ if !word.chars().all(char::is_alphabetic) => 0,
        4..=7 => 1,
        8..=LONGEST => 2,
        _ => 0,
    }
}

/// The first string after everything that begins with `prefix`.
fn after(prefix: &str) -> Option<String> {
    let mut out = prefix.to_owned();
    while let Some(last) = out.pop() {
        if let Some(next) = (last..=char::MAX).nth(1) {
            out.push(next);
            return Some(out);
        }
    }
    None
}

/// Compares `word` with every beginning of `term`, since endings differ. Returns the best beginning with
/// its number of wrong letters, and the letters after which nothing that begins with them can be near.
fn compare<'a>(word: &[char], term: &'a str, wrong: usize) -> (Option<(usize, &'a str)>, Option<&'a str>) {
    type Row = [usize; LONGEST + 1];
    let n = word.len();
    let (mut older, mut old): (Row, Row) = ([0; LONGEST + 1], std::array::from_fn(|j| j));
    let mut best: Option<(usize, usize, &str)> = None;
    let mut last = None;
    for (i, (at, c)) in term.char_indices().enumerate() {
        let mut row: Row = [0; LONGEST + 1];
        row[0] = i + 1;
        for j in 0..n {
            row[j + 1] = (old[j] + usize::from(c != word[j])).min(old[j + 1] + 1).min(row[j] + 1);
            if j > 0 && last == Some(word[j]) && c == word[j - 1] {
                row[j + 1] = row[j + 1].min(older[j - 1] + 1); // two letters swapped
            }
        }
        let here = &term[..at + c.len_utf8()];
        // Of equally near beginnings, the one closest in length reads as the word that was meant.
        let rank = (row[n], n.abs_diff(i + 1));
        if row[n] <= wrong && best.is_none_or(|b| rank <= (b.0, b.1)) {
            best = Some((rank.0, rank.1, here));
        }
        if row[..=n].iter().all(|d| *d > wrong) {
            return (best.map(|b| (b.0, b.2)), Some(here));
        }
        (older, old, last) = (old, row, Some(c));
    }
    (best.map(|b| (b.0, b.2)), None)
}

/// Where words are looked up.
#[derive(Clone, Copy)]
pub(crate) enum Words<'a> {
    /// The words of one search index, by the name of its table.
    Index(&'a str),
    /// The list that the full indexes of the archive share.
    Shared,
}

/// The query for the first word of the index `table` that is not before the one given.
fn next_in(db: &Connection, table: &str) -> Result<String> {
    db.execute_batch(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp.words_{table} USING fts5vocab(main, {table}, instance)"
    ))?;
    Ok(format!("SELECT term FROM temp.words_{table} WHERE term>=? ORDER BY term LIMIT 1"))
}

/// The words of the index `table` that can be the right spelling of another.
pub(crate) fn words_of(db: &Connection, table: &str) -> Result<Vec<String>> {
    let _reading = if db.is_autocommit() { Some(db.unchecked_transaction()?) } else { None };
    let mut next_term = db.prepare_cached(&next_in(db, table)?)?;
    let (mut out, mut from) = (Vec::new(), String::new());
    while let Some(term) = next_term.query_row([&from], |r| r.get::<_, String>(0)).optional()? {
        from = format!("{term}\0");
        // A longer word may begin with the right one, but then that one is nearly always there by itself.
        if (3..=LONGEST + 2).contains(&term.chars().count()) && term.chars().all(char::is_alphabetic) {
            out.push(term);
        }
    }
    Ok(out)
}

/// Words that `word` may have been meant to be, with the number of wrong letters. What has not been looked at by `until` is left out.
pub(crate) fn near(
    db: &Connection,
    words: Words,
    word: &str,
    wrong: usize,
    same_start: bool,
    until: Instant,
) -> Result<Vec<(usize, String)>> {
    // One transaction for the whole walk: otherwise every step takes and drops a lock.
    let _reading = if db.is_autocommit() { Some(db.unchecked_transaction()?) } else { None };
    let mut next_term = match words {
        Words::Index(table) => db.prepare_cached(&next_in(db, table)?)?,
        Words::Shared => db.prepare_cached("SELECT word FROM words WHERE word>=? ORDER BY word LIMIT 1")?,
    };
    let letters: Vec<char> = word.chars().collect();
    let first: String = letters.iter().take(1).collect();
    let end = if same_start { after(&first) } else { None };
    let mut from = Some(if same_start { first } else { String::new() });
    let mut out: Vec<(usize, String)> = Vec::new();
    while let Some(start) = from.take().filter(|_| Instant::now() < until) {
        let Some(term) = next_term.query_row([&start], |r| r.get::<_, String>(0)).optional()? else { break };
        if end.as_ref().is_some_and(|e| term >= *e) {
            break;
        }
        let (best, dead) = compare(&letters, &term, wrong);
        // The word itself, or the word without its ending, is not another spelling.
        if let Some((d, found)) = best.filter(|(d, found)| *d > 0 && !word.starts_with(found))
            && !out.iter().any(|(_, w)| w == found)
        {
            out.push((d, found.to_owned()));
        }
        from = dead.map_or_else(|| Some(term.clone() + "\0"), after);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best<'a>(word: &str, term: &'a str, wrong: usize) -> Option<(usize, &'a str)> {
        compare(&word.chars().collect::<Vec<_>>(), term, wrong).0
    }

    #[test]
    fn one_wrong_missing_extra_or_swapped_letter_is_one_mistake() {
        for typed in ["walrvs", "wlrus", "wallrus", "walrsu"] {
            assert_eq!(best(typed, "walrus", 1), Some((1, "walrus")), "{typed}");
        }
        assert_eq!(best("wolrvs", "walrus", 1), None);
    }

    #[test]
    fn endings_do_not_count_as_mistakes() {
        assert_eq!(best("kelmie", "kelimelerinden", 1), Some((1, "kelime")));
        assert_eq!(best("veritabnai", "veritabaninda", 2).map(|b| b.0), Some(1));
    }

    #[test]
    fn far_words_are_passed_over_together() {
        assert_eq!(compare(&['w', 'a', 'l', 'k'], "zebra", 1).1, Some("ze"));
        assert_eq!(after("ab").as_deref(), Some("ac"));
        assert_eq!(after("a\u{10ffff}").as_deref(), Some("b"));
        assert_eq!(after("\u{d7ff}").as_deref(), Some("\u{e000}"));
    }
}
