// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Notes that no longer hold: they name files that are gone, or say something else than a newer note.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::error::{Result, refused};
use crate::habits::Settled;
use crate::ingest::stable_hash;
use crate::ledger::topic;
use crate::paths::SCRATCH;
use crate::store::{Store, unpack};
use crate::text::{clip, fold, one_line, re};

const MOST: usize = 1500;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// These files or folders are not there any more.
    Missing(Vec<String>),
    /// A newer note says otherwise.
    Contradicts { id: i64, text: String },
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Stale {
    pub key: String,
    pub id: i64,
    pub ts: i64,
    pub text: String,
    pub cwd: String,
    pub scratch: bool,
    /// A brain is corrected, not deleted.
    pub brain: bool,
    pub why: Why,
}

struct Note {
    id: i64,
    ts: i64,
    brain: bool,
    project: String,
    cwd: String,
    text: String,
}

static WINDOWS: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?:^|[^\p{L}\p{N}])([A-Za-z]:[\\/][^\\/\s"'`<>|*?:;,()\[\]][^\s"'`<>|*?:;,()\[\]]*)"#));
static UNIX: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?:^|[\s"'`(\[=])(/(?:home|Users|etc|opt|var|usr|srv)/[^\s"'`<>|*?:;,()\[\]]+)"#));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| re(r"\d+(?:[.,]\d+)*"));
static NOT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:not|no|never|dont|doesnt|isnt|off|disabled|removed|degil|yok|hayir|asla|kapali|kapat\w*|kaldir\w*|silindi|\w{2,}(?:maz|mez|mayacak|meyecek|miyor|muyor|madi|medi)|nicht|kein\w*|nie|nunca|jamais|pas|nao|non|mai|niet|geen|не|нет|никогда)\b",
    )
});

/// Paths of this kind of computer that the text names in full.
fn paths_in(text: &str) -> Vec<&str> {
    let pattern: &Regex = if cfg!(windows) { &WINDOWS } else { &UNIX };
    pattern
        .captures_iter(text)
        .filter_map(|c| c.get(1))
        .map(|m| m.as_str().trim_end_matches(['.', '!', '…', '-', '\\', '/', '}']))
        // Parts left out, variables and placeholders name no real file.
        .filter(|p| p.len() > 4 && !p.contains("...") && !p.contains(['…', '%', '$', '{', '~']))
        .collect()
}

/// Whether the path is surely gone. In doubt it is not.
fn is_gone(path: &str) -> bool {
    let path = Path::new(path);
    if path.symlink_metadata().is_ok() {
        return false;
    }
    let Some(root) = path.ancestors().last().filter(|r| !r.as_os_str().is_empty()) else { return false };
    if !root.is_dir() {
        return false; // a drive that is not plugged in
    }
    // A name with a space ends too early in the text: "C:\My Files" is read as "C:\My".
    let mut at: PathBuf = path.to_owned();
    while let (Some(name), Some(parent)) = (at.file_name(), at.parent()) {
        if parent.is_dir() {
            let name = name.to_string_lossy().to_lowercase();
            let begins = |e: std::fs::DirEntry| {
                e.file_name().to_string_lossy().to_lowercase().strip_prefix(&name).is_some_and(|r| r.starts_with(' '))
            };
            return std::fs::read_dir(parent).is_ok_and(|mut list| !list.any(|e| e.is_ok_and(begins)));
        }
        at = parent.to_owned();
    }
    false
}

fn numbers(text: &str) -> BTreeSet<String> {
    NUMBER.find_iter(text).map(|m| m.as_str().replace(',', ".")).collect()
}

impl Store {
    fn standing_notes(&self) -> Result<Vec<Note>> {
        let mut query = self.db.prepare_cached(
            "SELECT m.id, m.ts, m.role, s.project, s.cwd, b.text
             FROM messages m JOIN bodies b ON b.id=m.id JOIN sessions s ON s.n=m.session
             WHERE m.role IN (6,7) AND m.size>0
               AND NOT EXISTS (SELECT 1 FROM ledger l WHERE l.id=m.id AND l.replaced<>0)
             ORDER BY m.id DESC LIMIT ?",
        )?;
        let rows = query.query_map([MOST as i64], |r| {
            Ok(Note {
                id: r.get(0)?,
                ts: r.get(1)?,
                brain: r.get::<_, i64>(2)? == 7,
                project: r.get(3)?,
                cwd: r.get(4)?,
                text: unpack(r.get_ref(5)?)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Notes and brains that probably no longer hold, newest first.
    pub fn stale(&self) -> Result<Vec<Stale>> {
        let notes = self.standing_notes()?;
        let done = self.settled(Settled::Stale)?;
        let mut out = Vec::new();
        let mut add = |note: &Note, why: Why, about: String| {
            let key = stable_hash(format!("{}\0{about}\0{}", note.id, note.text).as_bytes());
            if !done.contains(&key) {
                out.push(Stale {
                    key: key.to_string(),
                    id: note.id,
                    ts: note.ts,
                    text: clip(&one_line(&note.text), 400).into_owned(),
                    cwd: note.cwd.clone(),
                    scratch: note.project == SCRATCH,
                    brain: note.brain,
                    why,
                });
            }
        };
        let mut looked: HashMap<&str, bool> = HashMap::new();
        for note in &notes {
            let mut gone: Vec<String> = Vec::new();
            for path in paths_in(&note.text) {
                if *looked.entry(path).or_insert_with(|| is_gone(path)) && !gone.iter().any(|g| g == path) {
                    gone.push(path.to_owned());
                }
            }
            if !gone.is_empty() {
                gone.truncate(5);
                let about = gone.join("\0");
                add(note, Why::Missing(gone), about);
            }
        }
        // Words as sorted numbers, which are quick to compare.
        let mut names: HashMap<String, u32> = HashMap::new();
        let mut single = Vec::new();
        for note in notes.iter().filter(|n| !n.brain) {
            let mut words: Vec<u32> = topic(&note.text)
                .into_iter()
                .map(|w| {
                    let next = names.len() as u32;
                    *names.entry(w).or_insert(next)
                })
                .collect();
            words.sort_unstable();
            let folded = fold(&note.text).replace('\'', "");
            single.push((note, words, numbers(&folded), NOT.is_match(&folded)));
        }
        for (i, (new, words, count, not)) in single.iter().enumerate() {
            for (old, other, old_count, old_not) in &single[i + 1..] {
                let smaller = words.len().min(other.len());
                if smaller < 3 || new.project != old.project || words.len().max(other.len()) > smaller * 3 {
                    continue;
                }
                let shared = words.iter().filter(|w| other.binary_search(w).is_ok()).count();
                let differ =
                    not != old_not || (!count.is_empty() && !old_count.is_empty() && count.is_disjoint(old_count));
                if differ && shared >= 3 && shared * 5 >= smaller * 3 {
                    let text = clip(&one_line(&new.text), 400).into_owned();
                    add(old, Why::Contradicts { id: new.id, text }, new.id.to_string());
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.id));
        out.dedup_by_key(|s| s.id);
        out.truncate(200);
        Ok(out)
    }

    /// The user says that the note still holds.
    pub fn still_right(&self, key: &str) -> Result<()> {
        let key = key.parse().map_err(|_| refused("bad_key", "That is not one of the listed entries."))?;
        self.settle_these(Settled::Stale, &[key])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn paths_are_read_out_of_the_text() {
        let text = r"See https://x.org/a, C:\Users\a\b.rs. Not C:\...\x, %TEMP%\a or C:\Users\{name}\x; `D:/k/l`";
        assert_eq!(paths_in(text), [r"C:\Users\a\b.rs", "D:/k/l"]);
    }

    #[test]
    fn a_missing_drive_or_a_name_with_a_space_is_no_proof() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join("My Files")).unwrap();
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        assert!(is_gone(&at("gone.txt")) && is_gone(&at("no/such/file")));
        assert!(!is_gone(&at("My")) && !is_gone(&at("My Files")));
        assert!(!cfg!(windows) || !is_gone(r"Q:\not\there"));
    }
}
