// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What was done in a week, as a page or a text to show to others: numbers, folder names, decisions and
//! lessons. No full path, user name or address gets in.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fmt::Write as _;
use std::sync::LazyLock;
use std::time::Duration;

use chrono::{Datelike, Days, NaiveDate};
use regex::Regex;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Result, refused};
use crate::ledger::Entry;
use crate::paths::{SCRATCH, folder_key};
use crate::private;
use crate::store::Store;
use crate::text::{head, one_line, re, redact, tame};
use crate::timeline::today;
use crate::usage::{Tokens, day_of};

const WEEK: u32 = 7;
/// Longest lists; what is left out is counted.
const PROJECTS: usize = 12;
const POINTS: usize = 40;
const FILES: usize = 15;

#[derive(Clone, Debug, Serialize)]
pub struct SummaryDay {
    pub date: String,
    /// 0 is Monday.
    pub weekday: usize,
    pub chats: usize,
    pub requests: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SummaryProject {
    /// The name of the folder; empty for chats without a project.
    pub name: String,
    pub chats: usize,
    pub requests: usize,
}

/// A decision with its reason, or an error with its fix.
#[derive(Clone, Debug, Serialize)]
pub struct SummaryPoint {
    pub date: String,
    pub project: String,
    pub what: String,
    pub why: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SummaryFile {
    pub name: String,
    pub project: String,
    /// In how many chats it was changed.
    pub chats: usize,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct SummaryTotal {
    pub chats: usize,
    pub requests: usize,
    pub projects: usize,
    pub files: usize,
    pub decisions: usize,
    pub lessons: usize,
    pub tokens: Tokens,
}

/// Everything in it is already safe to show.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub from: String,
    /// The last day of the period.
    pub to: String,
    /// Oldest first, also days on which nothing happened.
    pub days: Vec<SummaryDay>,
    pub projects: Vec<SummaryProject>,
    pub decisions: Vec<SummaryPoint>,
    pub lessons: Vec<SummaryPoint>,
    pub files: Vec<SummaryFile>,
    pub total: SummaryTotal,
    /// Whether the tokens of every answer have been counted.
    pub complete: bool,
}

/// The labels around the numbers, in the user's language. What is missing stays English.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Words {
    pub lang: String,
    /// `ltr` or `rtl`.
    pub dir: String,
    pub title: String,
    pub day: String,
    /// Monday first.
    pub weekdays: [String; 7],
    pub chats: String,
    pub requests: String,
    pub days: String,
    pub projects: String,
    pub no_project: String,
    pub decisions: String,
    pub reason: String,
    pub lessons: String,
    pub fix: String,
    /// Heading of the most changed files.
    pub files: String,
    pub files_changed: String,
    pub tokens: String,
    pub input: String,
    pub output: String,
    pub cache_written: String,
    pub cache_read: String,
    /// `{n}` is the number of entries left out.
    pub more: String,
    pub nothing: String,
    pub incomplete: String,
    pub footer: String,
}

impl Default for Words {
    fn default() -> Self {
        let s = str::to_owned;
        Words {
            lang: s("en"),
            dir: s("ltr"),
            title: s("Summary"),
            day: s("Day"),
            weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(s),
            chats: s("Chats"),
            requests: s("Requests"),
            days: s("Day by day"),
            projects: s("Projects"),
            no_project: s("Without a project"),
            decisions: s("Decisions"),
            reason: s("Reason"),
            lessons: s("Lessons"),
            fix: s("Fix"),
            files: s("Most changed files"),
            files_changed: s("Files changed"),
            tokens: s("Tokens"),
            input: s("Input"),
            output: s("Output"),
            cache_written: s("Cache written"),
            cache_read: s("Cache read"),
            more: s("and {n} more"),
            nothing: s("Nothing happened in this period."),
            incomplete: s("Not every answer has been counted yet."),
            footer: s("Made with Antimatter"),
        }
    }
}

// Parts of a path. One with spaces only counts when another part follows, and not after a file name.
const TAIL: &str = r#"(?:(?:[^\s.\\/:*?"'`<>|,;]+(?: [^\s\\/:*?"'`<>|,;]+){1,3}|[^\s\\/:*?"'`<>|,;]+)[\\/]+)*(?:[^\s\\/:*?"'`<>|,;()\[\]{}]+)?"#;
static FULL_PATH: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r#"(?i)(?:\bfile:/+|\b[a-z]:[\\/]+|\\\\[\w.-]+[\\/]+|~[\\/]+){TAIL}|/(?:[^\s\\/:*?"'`<>|,;()\[\]{{}}]+/+)+(?:[^\s\\/:*?"'`<>|,;()\[\]{{}}]+)?"#
    ))
});
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| re(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}"));
/// Account names that say nothing about a person.
const NOBODY: &str =
    "user users admin administrator root home test dev ubuntu runner owner guest public default shared";

fn parts(path: &str) -> Vec<&str> {
    path.split(['/', '\\']).filter(|p| !p.is_empty()).collect()
}

/// The place of a user's own folder in a path.
fn user_part(parts: &[&str]) -> Option<usize> {
    let homes = ["users", "home", "documents and settings"];
    let at = parts.iter().take(3).position(|p| homes.contains(&p.to_lowercase().as_str()))?;
    (at + 1 < parts.len()).then_some(at + 1)
}

/// Finds a folder however it was written: with either slash, escaped, or the way Git Bash and WSL do.
pub(crate) fn folder_pattern(folder: &str) -> Option<String> {
    let all = parts(folder);
    let (start, rest) = match all.first()?.strip_suffix(':') {
        Some(drive) => (format!(r"(?:{0}:|/(?:mnt/)?{0}|/cygdrive/{0})[\\/]+", regex::escape(drive)), all.get(1..)?),
        None => (r"[\\/]+".to_owned(), &all[..]),
    };
    if rest.is_empty() {
        return None;
    }
    let rest: Vec<String> = rest.iter().map(|p| regex::escape(p)).collect();
    Some(format!("(?i){start}{}", rest.join(r"[\\/]+")))
}

/// Replaces what `find` matches, unless one of the letters around it belongs to the same word.
pub(crate) fn swap(text: &str, find: &Regex, inner: impl Fn(char) -> bool, with: impl Fn(&str) -> String) -> String {
    let (mut out, mut copied) = (String::with_capacity(text.len()), 0);
    for m in find.find_iter(text) {
        let before = text[..m.start()].chars().next_back();
        let after = text[m.end()..].chars().next();
        if before.is_some_and(&inner) || after.is_some_and(&inner) {
            continue;
        }
        out.push_str(&text[copied..m.start()]);
        out.push_str(&with(m.as_str()));
        copied = m.end();
    }
    out.push_str(&text[copied..]);
    out
}

/// The user's folder on this computer, as text.
pub(crate) fn home_folder() -> String {
    env::home_dir().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Finds the names of the accounts these folders belong to.
pub(crate) fn account_names<'a>(home: &'a str, folders: impl Iterator<Item = &'a str>) -> Vec<Regex> {
    let own = parts(home).last().copied();
    let others = folders.filter_map(|f| {
        let all = parts(f);
        user_part(&all).map(|at| all[at])
    });
    let names: HashSet<String> = own.into_iter().chain(others).map(str::to_lowercase).collect();
    names
        .iter()
        .filter(|n| n.chars().count() > 1 && !n.ends_with(':') && !NOBODY.split(' ').any(|w| w == *n))
        .map(|n| re(&format!("(?i){}", regex::escape(n))))
        .collect()
}

/// Takes out what tells where the files are and whose they are.
struct Veil {
    home: String,
    folders: Vec<Regex>,
    names: Vec<Regex>,
}

impl Veil {
    fn new(home: &str, folders: &HashSet<String>) -> Self {
        let mut known: Vec<&str> = folders.iter().map(String::as_str).chain([home]).collect();
        // The deepest first, so that a folder inside another is found whole.
        known.sort_by_key(|f| (std::cmp::Reverse(f.len()), *f));
        Veil {
            home: folder_key(home.as_ref()),
            names: account_names(home, folders.iter().map(String::as_str)),
            folders: known
                .into_iter()
                .filter_map(folder_pattern)
                .map(|p| re(&format!(r"{p}(?:[\\/]+{TAIL})?")))
                .collect(),
        }
    }

    /// What is left of a path: its last part, and of a user's folder not even that.
    fn last_part(&self, path: &str) -> String {
        let all = parts(path);
        if user_part(&all).is_some_and(|at| at + 1 == all.len()) || folder_key(path.as_ref()) == self.home {
            return "~".to_owned();
        }
        all.last().map_or("…", |p| *p).to_owned()
    }

    fn cover(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for folder in &self.folders {
            text = swap(&text, folder, |c| c.is_alphanumeric() || matches!(c, '_' | '-'), |p| self.last_part(p));
        }
        // A slash inside an address on the web, or in `./a/b`, does not begin a full path.
        let inner = |c: char| c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~');
        text = swap(&text, &FULL_PATH, inner, |p| self.last_part(p));
        text = ADDRESS.replace_all(&text, "…").into_owned();
        for name in &self.names {
            text = swap(&text, name, char::is_alphanumeric, |_| "…".to_owned());
        }
        text
    }

    /// Archived text as one safe line of at most `chars` characters.
    fn line(&self, text: &str, chars: usize) -> String {
        short(&self.cover(&one_line(&tame(&redact(text)))), chars)
    }

    /// The name of a project's folder.
    fn project(&self, cwd: &str, scratch: bool) -> String {
        let all = parts(cwd);
        match all.last() {
            Some(name) if !scratch && !name.ends_with(':') => {
                if self.last_part(cwd) == "~" {
                    "~".to_owned()
                } else {
                    self.line(name, 80)
                }
            }
            _ => String::new(),
        }
    }
}

pub(crate) fn short(text: &str, chars: usize) -> String {
    let kept = head(text, chars);
    if kept.len() == text.len() { text.to_owned() } else { format!("{}…", kept.trim_end()) }
}

fn point(veil: &Veil, entry: &Entry) -> SummaryPoint {
    SummaryPoint {
        date: day_of(entry.ts).to_string(),
        project: if entry.everywhere { String::new() } else { veil.project(&entry.cwd, entry.scratch) },
        what: veil.line(&entry.what, 300),
        why: veil.line(&entry.why, 500),
    }
}

impl Store {
    /// `days` days beginning with `first`, or the last ones when it is `None`. 0 days means a week; the
    /// most is 31.
    pub fn summary(&self, first: Option<NaiveDate>, days: u32) -> Result<Summary> {
        let bad = || refused("bad_date", "This date is out of range.");
        let days = if days == 0 { WEEK } else { days.min(31) };
        let first = match first {
            Some(first) => first,
            None => today().checked_sub_days(Days::new(u64::from(days) - 1)).ok_or_else(bad)?,
        };
        // Another process may be writing; the summary then says that the tokens are not complete.
        let complete = self.read_usage(Duration::from_secs(3)).unwrap_or(false);
        let mut line = self.timeline(first, days)?;
        // The page may be passed on, so what is private by now is left out, also what was archived before that.
        let private = private::folders(&self.db)?;
        let hidden = |id: &str, cwd: &str| private::is_private(&self.db, id, cwd);
        for day in &mut line.days {
            let mut open = Vec::with_capacity(day.chats.len());
            for chat in day.chats.drain(..) {
                if !hidden(&chat.id, &chat.cwd)? {
                    open.push(chat);
                }
            }
            day.chats = open;
        }
        let from_hidden = |entry: &Entry| -> Result<bool> {
            let Some(source) = &entry.source else { return Ok(private::covers(&private, &entry.cwd)) };
            let chat: Option<(String, String)> = self
                .db
                .prepare_cached("SELECT s.id, s.cwd FROM messages m JOIN sessions s ON s.n=m.session WHERE m.id=?")?
                .query_row([source.id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            Ok(private::covers(&private, &entry.cwd) || chat.is_some_and(|(id, cwd)| hidden(&id, &cwd).unwrap_or(true)))
        };

        let mut places: BTreeMap<String, (String, bool, HashSet<&str>, usize)> = BTreeMap::new();
        let mut by_date: HashMap<&str, (usize, usize)> = HashMap::new();
        let (mut decisions, mut lessons) = (Vec::new(), Vec::new());
        let mut folders: HashSet<String> = HashSet::new();
        for day in &line.days {
            let requests = day.chats.iter().map(|c| c.requests).sum();
            by_date.insert(&day.date, (day.chats.len(), requests));
            for chat in &day.chats {
                folders.insert(chat.cwd.clone());
                let key = if chat.scratch { SCRATCH.to_owned() } else { folder_key(chat.cwd.as_ref()) };
                let place = places.entry(key).or_insert_with(|| (chat.cwd.clone(), chat.scratch, HashSet::new(), 0));
                place.2.insert(&chat.id);
                place.3 += chat.requests;
            }
            // One that was replaced no longer holds.
            for (from, to) in [(&day.decisions, &mut decisions), (&day.lessons, &mut lessons)] {
                for entry in from.iter().filter(|e| e.replaced.is_none()) {
                    if !from_hidden(entry)? {
                        to.push(entry);
                    }
                }
            }
        }
        folders.extend(decisions.iter().chain(&lessons).map(|e| e.cwd.clone()));

        let mut query = self.db.prepare_cached(
            "SELECT t.path, s.cwd, s.project, s.id FROM touched t JOIN messages m ON m.id=t.id JOIN sessions s ON s.n=t.session
             WHERE s.kind=1 AND m.ts>=? AND m.ts<? ORDER BY t.id DESC",
        )?;
        let mut rows = query.query(params![line.from, line.to])?;
        let mut touched: Vec<(String, String, bool, usize)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        while let Some(r) = rows.next()? {
            let (path, cwd): (String, String) = (r.get(0)?, r.get(1)?);
            if hidden(&r.get::<_, String>(3)?, &cwd)? || private::covers(&private, &path) {
                continue;
            }
            let place = *at.entry(folder_key(path.as_ref())).or_insert(touched.len());
            if place == touched.len() {
                folders.insert(cwd.clone());
                touched.push((path, cwd, r.get::<_, String>(2)? == SCRATCH, 0));
            }
            touched[place].3 += 1;
        }
        let file_count = touched.len();
        touched.sort_by_key(|t| std::cmp::Reverse(t.3)); // among equals the newest stays first
        touched.truncate(FILES);

        folders.retain(|f| !f.is_empty() && f != crate::store::GENERAL);
        let veil = Veil::new(&home_folder(), &folders);
        let total = SummaryTotal {
            chats: places.values().flat_map(|p| &p.2).collect::<HashSet<_>>().len(),
            requests: places.values().map(|p| p.3).sum(),
            projects: places.keys().filter(|k| *k != SCRATCH).count(),
            files: file_count,
            decisions: decisions.len(),
            lessons: lessons.len(),
            tokens: line.total.tokens,
        };
        let mut projects: Vec<SummaryProject> = places
            .into_values()
            .map(|(cwd, scratch, chats, requests)| SummaryProject {
                name: veil.project(&cwd, scratch),
                chats: chats.len(),
                requests,
            })
            .collect();
        projects.sort_by(|a, b| b.requests.cmp(&a.requests).then(a.name.cmp(&b.name)));
        projects.truncate(PROJECTS);
        let files = touched
            .into_iter()
            .map(|(path, cwd, scratch, chats)| SummaryFile {
                name: veil.line(parts(&path).last().unwrap_or(&""), 80),
                project: veil.project(&cwd, scratch),
                chats,
            })
            .collect();

        // Days that are still to come are not empty days.
        let end = |d: &NaiveDate| *d <= today() || first > today();
        let days: Vec<SummaryDay> = first
            .iter_days()
            .take(days as usize)
            .take_while(end)
            .map(|d| {
                let date = d.to_string();
                let (chats, requests) = by_date.get(date.as_str()).copied().unwrap_or_default();
                SummaryDay { date, weekday: d.weekday().num_days_from_monday() as usize, chats, requests }
            })
            .collect();
        Ok(Summary {
            from: first.to_string(),
            to: days.last().map_or_else(|| first.to_string(), |d| d.date.clone()),
            days,
            projects,
            decisions: decisions.into_iter().take(POINTS).map(|e| point(&veil, e)).collect(),
            lessons: lessons.into_iter().take(POINTS).map(|e| point(&veil, e)).collect(),
            files,
            total,
            complete,
        })
    }
}

/// Groups of three digits with a narrow space, which reads the same in every language.
fn number(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(d);
    }
    out
}

fn count(n: usize) -> String {
    number(i64::try_from(n).unwrap_or(i64::MAX))
}

/// For the content of an element and for a quoted attribute.
fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Text that stays plain text in Markdown: no link, picture, heading or HTML comes out of it.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in one_line(text).chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '&' | '!') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

const STYLE: &str = "\
:root{color-scheme:light dark;--page:#f9f9f7;--card:#fcfcfb;--ink:#0b0b0b;--soft:#52514e;--line:#e1e0d9;--bar:#2a78d6}\
@media(prefers-color-scheme:dark){:root{--page:#0d0d0d;--card:#1a1a19;--ink:#fff;--soft:#c3c2b7;--line:#2c2c2a;--bar:#3987e5}}\
*{box-sizing:border-box}\
body{margin:0;background:var(--page);color:var(--ink);font:16px/1.5 system-ui,-apple-system,'Segoe UI',sans-serif;overflow-wrap:anywhere}\
main{max-width:46rem;margin:0 auto;padding:2rem 1rem 3rem}\
h1{font-size:1.6rem;line-height:1.2;margin:0}h2{font-size:1.05rem;margin:0 0 .75rem}\
p{margin:0}.soft{color:var(--soft);font-size:.875rem}\
section{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:1rem;margin-top:1rem}\
dl{display:grid;grid-template-columns:repeat(auto-fit,minmax(8rem,1fr));gap:1rem;margin:0}\
dt{color:var(--soft);font-size:.875rem}dd{margin:0;font-size:1.35rem;font-weight:600}\
table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}\
th,td{padding:.3rem 0;text-align:start;font-weight:400;vertical-align:middle}\
thead th{color:var(--soft);font-size:.8rem}\
.n{text-align:end;white-space:nowrap;padding-inline-start:.75rem}\
.d{width:30%;padding-inline-end:.75rem}.d .soft{white-space:nowrap}.b{width:50%}\
.b i{display:block;height:.75rem;background:var(--bar);border-start-end-radius:4px;border-end-end-radius:4px}\
ul{list-style:none;margin:0;padding:0}li{padding:.6rem 0;border-top:1px solid var(--line)}li:first-child{border-top:0;padding-top:0}\
footer{margin-top:1.5rem}\
@media(max-width:30rem){.d{width:35%}.b{width:30%}.d .soft{display:block}}\
@media print{body{background:none}section{break-inside:avoid}.b i{print-color-adjust:exact}}";

impl Summary {
    fn is_empty(&self) -> bool {
        let t = &self.total;
        t.requests + t.files + t.decisions + t.lessons == 0 && t.tokens.all() == 0
    }

    fn figures<'w>(&self, words: &'w Words) -> [(&'w str, String); 6] {
        let t = &self.total;
        [
            (&words.chats, count(t.chats)),
            (&words.requests, count(t.requests)),
            (&words.projects, count(t.projects)),
            (&words.files_changed, count(t.files)),
            (&words.decisions, count(t.decisions)),
            (&words.lessons, count(t.lessons)),
        ]
    }

    fn token_figures<'w>(&self, words: &'w Words) -> [(&'w str, String); 5] {
        let t = self.total.tokens;
        [
            (&words.tokens, number(t.all())),
            (&words.input, number(t.input)),
            (&words.output, number(t.output)),
            (&words.cache_written, number(t.written)),
            (&words.cache_read, number(t.read)),
        ]
    }

    /// Headings, entries, how many there are in all, and the label of the second line.
    fn points<'a>(&'a self, words: &'a Words) -> [(&'a str, &'a [SummaryPoint], usize, &'a str); 2] {
        [
            (&words.decisions, &self.decisions, self.total.decisions, &words.reason),
            (&words.lessons, &self.lessons, self.total.lessons, &words.fix),
        ]
    }

    pub fn markdown(&self, words: &Words) -> String {
        let mut out = format!("# {}\n\n{} – {}\n", plain(&words.title), self.from, self.to);
        if self.is_empty() {
            let _ = write!(out, "\n{}\n", plain(&words.nothing));
            return out;
        }
        out.push('\n');
        for (label, value) in self.figures(words) {
            let _ = writeln!(out, "- {}: **{value}**", plain(label));
        }
        let _ = write!(
            out,
            "\n## {}\n\n| {} | {} | {} |\n|---|---:|---:|\n",
            plain(&words.days),
            plain(&words.day),
            plain(&words.requests),
            plain(&words.chats)
        );
        for day in &self.days {
            let name = plain(words.weekdays.get(day.weekday).map_or("", String::as_str));
            let _ = writeln!(out, "| {} {name} | {} | {} |", day.date, count(day.requests), count(day.chats));
        }
        if !self.projects.is_empty() {
            let _ = write!(
                out,
                "\n## {0}\n\n| {0} | {1} | {2} |\n|---|---:|---:|\n",
                plain(&words.projects),
                plain(&words.requests),
                plain(&words.chats)
            );
            for p in &self.projects {
                let name = plain(if p.name.is_empty() { &words.no_project } else { &p.name });
                let _ = writeln!(out, "| {name} | {} | {} |", count(p.requests), count(p.chats));
            }
        }
        for (heading, entries, all, label) in self.points(words) {
            if entries.is_empty() {
                continue;
            }
            let _ = write!(out, "\n## {}\n\n", plain(heading));
            for e in entries {
                let place = if e.project.is_empty() { String::new() } else { format!(" · {}", plain(&e.project)) };
                let _ = writeln!(out, "- **{}** ({}{place})", plain(&e.what), e.date);
                if !e.why.is_empty() {
                    let _ = writeln!(out, "  {}: {}", plain(label), plain(&e.why));
                }
            }
            if all > entries.len() {
                let _ = writeln!(out, "- {}", plain(&words.more.replace("{n}", &count(all - entries.len()))));
            }
        }
        if !self.files.is_empty() {
            let _ = write!(out, "\n## {}\n\n", plain(&words.files));
            for f in &self.files {
                let place = if f.project.is_empty() { String::new() } else { format!(" ({})", plain(&f.project)) };
                let _ = writeln!(out, "- **{}**{place} · {}: {}", plain(&f.name), plain(&words.chats), count(f.chats));
            }
        }
        let _ = write!(out, "\n## {}\n\n", plain(&words.tokens));
        for (label, value) in self.token_figures(words) {
            let _ = writeln!(out, "- {}: **{value}**", plain(label));
        }
        if !self.complete {
            let _ = write!(out, "\n{}\n", plain(&words.incomplete));
        }
        out
    }

    /// One file that needs nothing else: no script, no picture, no request to anywhere.
    pub fn page(&self, words: &Words) -> String {
        let dir = if words.dir == "rtl" { "rtl" } else { "ltr" };
        let mut out = format!(
            "<!doctype html>\n<html lang=\"{}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta name=\"color-scheme\" content=\"light dark\">\n<meta name=\"referrer\" content=\"no-referrer\">\n\
             <title>{title} {from} – {to}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n<header>\n\
             <h1>{title}</h1>\n<p class=\"soft\"><bdi>{from} – {to}</bdi></p>\n</header>\n",
            html(&words.lang),
            title = html(&words.title),
            from = self.from,
            to = self.to,
        );
        if self.is_empty() {
            let _ = writeln!(out, "<section><p>{}</p></section>", html(&words.nothing));
        } else {
            self.sections(words, &mut out);
        }
        let _ = write!(out, "<footer class=\"soft\">{}</footer>\n</main>\n</body>\n</html>\n", html(&words.footer));
        out
    }

    fn sections(&self, words: &Words, out: &mut String) {
        let figures = |out: &mut String, all: &[(&str, String)]| {
            out.push_str("<dl>\n");
            for (label, value) in all {
                let _ = writeln!(out, "<div><dt>{}</dt><dd>{value}</dd></div>", html(label));
            }
            out.push_str("</dl>\n");
        };
        out.push_str("<section>\n");
        figures(out, &self.figures(words));
        out.push_str("</section>\n");

        let days = self.days.iter().map(|d| {
            let name = words.weekdays.get(d.weekday).map_or("", String::as_str);
            let label = format!("{} <span class=\"soft\">{}</span>", html(name), d.date);
            (label, d.requests, d.chats)
        });
        bars(out, words, &words.days, &words.day, &days.collect::<Vec<_>>());
        let projects = self.projects.iter().map(|p| {
            let name = if p.name.is_empty() { &words.no_project } else { &p.name };
            (format!("<bdi>{}</bdi>", html(name)), p.requests, p.chats)
        });
        bars(out, words, &words.projects, &words.projects, &projects.collect::<Vec<_>>());

        for (heading, entries, all, label) in self.points(words) {
            if entries.is_empty() {
                continue;
            }
            let _ = write!(out, "<section>\n<h2>{}</h2>\n<ul>\n", html(heading));
            for e in entries {
                let _ = write!(out, "<li><p><strong><bdi>{}</bdi></strong></p>", html(&e.what));
                if !e.why.is_empty() {
                    let _ = write!(out, "<p>{}: <bdi>{}</bdi></p>", html(label), html(&e.why));
                }
                let place = if e.project.is_empty() { String::new() } else { format!(" · {}", html(&e.project)) };
                let _ = writeln!(out, "<p class=\"soft\"><bdi>{}{place}</bdi></p></li>", e.date);
            }
            if all > entries.len() {
                let more = words.more.replace("{n}", &count(all - entries.len()));
                let _ = writeln!(out, "<li class=\"soft\">{}</li>", html(&more));
            }
            out.push_str("</ul>\n</section>\n");
        }

        if !self.files.is_empty() {
            let _ = write!(
                out,
                "<section>\n<h2>{}</h2>\n<table>\n<thead><tr><td></td><th scope=\"col\" class=\"n\">{}</th></tr></thead>\n<tbody>\n",
                html(&words.files),
                html(&words.chats)
            );
            for f in &self.files {
                let _ = writeln!(
                    out,
                    "<tr><th scope=\"row\"><bdi>{}</bdi> <bdi class=\"soft\">{}</bdi></th><td class=\"n\">{}</td></tr>",
                    html(&f.name),
                    html(&f.project),
                    count(f.chats)
                );
            }
            out.push_str("</tbody>\n</table>\n</section>\n");
        }

        out.push_str("<section>\n");
        figures(out, &self.token_figures(words));
        if !self.complete {
            let _ = writeln!(out, "<p class=\"soft\">{}</p>", html(&words.incomplete));
        }
        out.push_str("</section>\n");
    }
}

/// A table whose bars show the requests. The labels are HTML already.
fn bars(out: &mut String, words: &Words, heading: &str, first: &str, rows: &[(String, usize, usize)]) {
    if rows.is_empty() {
        return;
    }
    let most = rows.iter().map(|r| r.1).max().unwrap_or(0).max(1);
    let _ = write!(
        out,
        "<section>\n<h2>{}</h2>\n<table>\n<thead><tr><th scope=\"col\">{}</th><td></td><th scope=\"col\" class=\"n\">{}</th>\
         <th scope=\"col\" class=\"n\">{}</th></tr></thead>\n<tbody>\n",
        html(heading),
        html(first),
        html(&words.requests),
        html(&words.chats)
    );
    for (label, requests, chats) in rows {
        // Anything above zero can be seen.
        let width = if *requests == 0 { 0 } else { (requests * 100 / most).max(1) };
        let _ = writeln!(
            out,
            "<tr><th scope=\"row\" class=\"d\">{label}</th><td class=\"b\"><i style=\"width:{width}%\"></i></td>\
             <td class=\"n\">{}</td><td class=\"n\">{}</td></tr>",
            count(*requests),
            count(*chats)
        );
    }
    out.push_str("</tbody>\n</table>\n</section>\n");
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::error::Error;
    use crate::ledger::NewDecision;
    use crate::paths::{AppFolders, Paths};
    use crate::text::when;

    fn store(root: &Path, project: &Path) -> Store {
        fs::create_dir_all(root.join("claude/projects/p")).unwrap();
        let paths = Paths {
            home: root.join("home"),
            claude: root.join("claude"),
            claude_json: root.join("claude.json"),
            app_data: Vec::new(),
            apps: AppFolders::default(),
            project: project.to_owned(),
        };
        Store::open(paths, Duration::from_secs(5)).unwrap()
    }

    fn veil(home: &str, folders: &[&str]) -> Veil {
        Veil::new(home, &folders.iter().map(|f| (*f).to_owned()).collect())
    }

    #[test]
    fn a_week_is_told_without_paths_names_or_markup() {
        let dir = TempDir::new().unwrap();
        let work = dir.path().join("my <b>project");
        let store = store(dir.path(), &work);
        let now = chrono::Utc::now().to_rfc3339();
        let file = work.join("src").join("walrus&co.rs");
        let line = |uuid: &str, kind: &str, content: serde_json::Value| {
            json!({"type": kind, "uuid": uuid, "sessionId": "s1", "cwd": work, "timestamp": now, "message":
                {"id": uuid, "model": "m", "role": kind, "content": content, "usage": {"input_tokens": 1234567, "output_tokens": 5}}})
            .to_string()
                + "\n"
        };
        let lines = [
            line("a", "user", json!("Build the walrus page")),
            line(
                "b",
                "assistant",
                json!([{"type": "tool_use", "name": "Write", "input": {"file_path": file, "content": "x"}}]),
            ),
            line("c", "user", json!("And now the second one")),
        ];
        fs::write(dir.path().join("claude/projects/p/s1.jsonl"), lines.concat()).unwrap();
        assert!(store.sync(Some(Duration::from_secs(20))).unwrap());
        let decision = format!("Keep <script>alert(1)</script> ![x](http://e.vil) in {}", file.display());
        let new = NewDecision { decision: &decision, reason: "Mail jo@example.com", ..NewDecision::default() };
        store.decide(&new).unwrap();
        store.learn("The build fails", "", &format!("Delete {}", home_folder())).unwrap();

        let summary = store.summary(None, 0).unwrap();
        assert_eq!(summary.days.len(), 7);
        assert_eq!((summary.days[6].chats, summary.days[6].requests), (1, 2));
        assert_eq!((summary.total.projects, summary.total.files, summary.total.tokens.input), (1, 1, 1_234_567));
        assert_eq!(summary.files[0].name, "walrus&co.rs");
        assert_eq!((summary.decisions.len(), summary.lessons.len()), (1, 1));
        assert!(when(1).len() > 1 && summary.complete);

        let words = Words { title: "A \"week\" <i>".into(), lang: "x\" onload=\"y".into(), ..Words::default() };
        let (page, text) = (summary.page(&words), summary.markdown(&words));
        let root = dir.path().to_string_lossy().into_owned();
        let user = parts(&home_folder()).last().unwrap().to_lowercase();
        for out in [&page, &text, &serde_json::to_string(&summary).unwrap()] {
            assert!(!out.contains(&root) && !out.contains("example.com"), "{out}");
            assert!(!out.contains(parts(&root).last().unwrap()), "{out}");
            assert!(!out.contains(&home_folder()), "{out}");
            if !NOBODY.split(' ').any(|w| w == user) {
                assert!(!out.to_lowercase().contains(&user), "{out}");
            }
        }
        assert!(
            !page.contains("<script")
                && !page.contains("<i>")
                && !page.contains("<b>")
                && !page.contains(" onload=\"y")
        );
        assert!(!page.contains("src=") && !page.contains("href=") && !page.contains("url("));
        assert!(
            page.contains("walrus&amp;co.rs") && page.contains("my &lt;b&gt;project") && page.contains("width:100%")
        );
        assert!(page.contains("content=\"default-src 'none'; style-src 'unsafe-inline'\""));
        assert!(page.contains("1\u{202f}234\u{202f}567"));
        assert!(text.contains(r"\!\[x\](http://e.vil)") && text.contains(r"\<script\>"), "{text}");
    }

    #[test]
    fn what_is_private_now_is_not_told() {
        let dir = TempDir::new().unwrap();
        let (secret, open) = (dir.path().join("secret"), dir.path().join("open"));
        let store = store(dir.path(), &secret);
        let now = chrono::Utc::now().to_rfc3339();
        for (chat, cwd) in [("s1", &secret), ("s2", &open), ("s3", &open)] {
            let line = |uuid: &str, kind: &str, content: serde_json::Value| {
                json!({"type": kind, "uuid": format!("{chat}{uuid}"), "sessionId": chat, "cwd": cwd, "timestamp": now,
                    "message": {"id": uuid, "model": "m", "role": kind, "content": content}})
                .to_string()
                    + "\n"
            };
            let file = cwd.join(format!("{chat}.rs"));
            let write = json!([{"type": "tool_use", "name": "Write", "input": {"file_path": file, "content": "x"}}]);
            let lines = line("a", "user", json!("Build it")) + &line("b", "assistant", write);
            fs::write(dir.path().join(format!("claude/projects/p/{chat}.jsonl")), lines).unwrap();
        }
        assert!(store.sync(Some(Duration::from_secs(20))).unwrap());
        store.decide(&NewDecision { decision: "Fire the walrus", reason: "Costs", ..NewDecision::default() }).unwrap();
        let of_chat = NewDecision {
            decision: "Hire a penguin",
            reason: "Cheap",
            everywhere: true,
            session: Some("s3"),
            ..NewDecision::default()
        };
        store.decide(&of_chat).unwrap();
        let total = |s: &Summary| (s.total.chats, s.total.requests, s.total.files, s.total.decisions);
        assert_eq!(total(&store.summary(None, 0).unwrap()), (3, 3, 3, 2));

        store.set_private_folder(&secret.to_string_lossy(), true).unwrap();
        store.skip_session("s3", true).unwrap();
        let summary = store.summary(None, 0).unwrap();
        let page = summary.page(&Words::default());
        for word in ["walrus", "penguin", "secret", "s1.rs", "s3.rs"] {
            assert!(!page.contains(word), "{word}: {page}");
        }
        assert!(page.contains("s2.rs"));
        assert_eq!(total(&summary), (1, 1, 1, 0));
    }

    #[test]
    fn a_period_without_anything_says_so() {
        let dir = TempDir::new().unwrap();
        let store = store(dir.path(), dir.path());
        let first = NaiveDate::from_ymd_opt(2020, 1, 6);
        let summary = store.summary(first, 500).unwrap();
        assert_eq!((summary.days.len(), summary.to.as_str(), summary.days[0].weekday), (31, "2020-02-05", 0));
        let words: Words = serde_json::from_value(json!({"lang": "ar", "dir": "rtl", "nothing": "لا شيء"})).unwrap();
        let page = summary.page(&words);
        assert!(page.contains("lang=\"ar\" dir=\"rtl\"") && page.contains("لا شيء") && !page.contains("<table"));
        assert!(summary.markdown(&words).contains("لا شيء"));
        let late = store.summary(Some(NaiveDate::MAX), 7);
        assert!(matches!(late, Err(Error::Refused { code: "bad_date", .. })));
    }

    #[test]
    fn paths_lose_all_but_their_last_part() {
        let windows = veil(r"C:\Users\Jo Doe", &[r"D:\Case files\Ann Lee (2)\work", r"C:\Users\Jo Doe\code\app"]);
        for (text, safe) in [
            (r"see D:\Case files\Ann Lee (2)\work\a.txt now", "see a.txt now"),
            (r#""d:\\case files\\ann lee (2)\\work\\sub\\a.txt""#, r#""a.txt""#),
            (r"D:\Case files\Ann Lee (2)\work", "work"),
            (r"C:\Users\Jo Doe is home", "~ is home"),
            ("/c/Users/Jo Doe/code/app/src/b.rs", "b.rs"),
            (r"E:\Other files\Ann (1)\c.txt, and more", "c.txt, and more"),
            (r"\\server\share\x\d.txt", "d.txt"),
            (r"C:\Users\someone", "~"),
            ("jo doe wrote it, Jo Doering did not", "… wrote it, Jo Doering did not"),
            ("https://example.org/a/b and and/or and ./a/b", "https://example.org/a/b and and/or and ./a/b"),
        ] {
            assert_eq!(windows.cover(text), safe, "{text}");
        }
        let unix = veil("/home/jo", &["/home/jo/app", "/srv/it's here"]);
        for (text, safe) in [
            ("(/home/jo/app/src/a.rs)", "(a.rs)"),
            ("/srv/it's here/x/a.rs", "a.rs"),
            ("file:///home/kim/notes/b.md", "b.md"),
            ("/home/jo-old/z and /home/kim", "z and ~"),
            ("~/deep/down/c.rs with /fix", "c.rs with /fix"),
            ("-home-jo-app and joy", "-home-…-app and joy"),
        ] {
            assert_eq!(unix.cover(text), safe, "{text}");
        }
        assert_eq!(unix.project("/home/jo", false), "~");
        assert_eq!(unix.project("/home/jo/app", false), "app");
        assert_eq!(unix.project("/home/jo/app", true), "");
    }

    #[test]
    fn a_common_account_name_is_not_taken_out_of_the_text() {
        assert_eq!(veil("/root", &[]).cover("the root cause"), "the root cause");
    }
}
