// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A skill made from a chat: what is worth keeping of it, a first draft, and the finished skill on the
//! shelf beside the downloaded ones.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::LazyLock;
use std::{fs, process};

use regex::Regex;
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

use crate::error::{Result, refused};
use crate::ingest::is_notice;
use crate::ledger::{EntryKind, topic};
use crate::scan;
use crate::shelf::{Added, Shelf, check_slug, now};
use crate::store::{Role, Store, body};
use crate::summary::{account_names, folder_pattern, home_folder, short, swap};
use crate::text::{fold, one_line, re, redact, tame, visible};

/// Marks a skill the user made; downloaded ones carry their author and a repository.
pub const OWN: &str = "you";

/// Characters for each part of the material, about 9000 in all.
const TITLE: usize = 120;
const REQUESTS: usize = 2300;
const COMMANDS: usize = 2500;
const FAILED: usize = 2000;
const FILES: usize = 900;
const ANSWER: usize = 1100;
/// Only the end of a very long chat is read for commands.
const MESSAGES: i64 = 6000;

const MOST_ABOUT: usize = 1024;
const MOST_TEXT: usize = 100_000;

static CALL: LazyLock<Regex> = LazyLock::new(|| re(r"^\[([\w.:-]+)\] (\{.*)$"));
static GO: LazyLock<Regex> = LazyLock::new(|| re(r#"^(?:cd|Set-Location)\s+(?:"[^"]*"|'[^']*'|\S+)\s*(?:&&|;|\n)\s*"#));
/// Commands that only look around teach nothing.
const LOOKING: &str = "ls dir cat type head tail pwd cd echo grep rg find wc which where tree stat file \
    get-childitem get-content select-string get-location sleep";
/// Device names of Windows, which cannot be folders there.
const DEVICES: &str =
    "con prn aux nul com1 com2 com3 com4 com5 com6 com7 com8 com9 lpt1 lpt2 lpt3 lpt4 lpt5 lpt6 lpt7 lpt8 lpt9";

#[derive(Clone, Debug, Serialize)]
pub struct Failed {
    pub command: String,
    pub error: String,
    /// The lesson that was kept, or the command that worked next; empty when neither is known.
    pub fix: String,
}

/// What a skill can be written from. Everything in it is redacted and bounded.
#[derive(Clone, Debug, Serialize)]
pub struct Material {
    pub title: String,
    /// Oldest first.
    pub requests: Vec<String>,
    /// Commands that worked, in order.
    pub commands: Vec<String>,
    pub failed: Vec<Failed>,
    /// Relative to the folder of the chat; of files outside it only the name.
    pub files: Vec<String>,
    pub answer: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Draft {
    pub name: String,
    pub description: String,
    /// SKILL.md without its header.
    pub text: String,
}

/// What came out of a command.
#[derive(Debug, PartialEq)]
enum Outcome {
    Worked,
    Failed(String),
    Unknown,
}

fn outcome(result: &str) -> Outcome {
    let text = result.trim_start();
    if let Some(rest) = text.strip_prefix("Exit code ") {
        let (code, error) = rest.split_once('\n').unwrap_or((rest, ""));
        return if code.trim() == "0" {
            Outcome::Worked
        } else {
            Outcome::Failed(format!("Exit code {code}\n{error}"))
        };
    }
    // Refused, stopped or still running: that says nothing about the command.
    let open = [
        "The user doesn't want",
        "Permission ",
        "Command running in background",
        "[Request interrupted",
        "<tool_use_error>",
    ];
    if open.iter().any(|o| text.starts_with(o)) { Outcome::Unknown } else { Outcome::Worked }
}

/// The tool calls in a message: the command, or `None` for another tool or one that was cut.
fn calls(role: i64, text: &str) -> Vec<Option<String>> {
    // The output of a tool may look like a call further down.
    if role == Role::Tool as i64 && !text.lines().next().is_some_and(|l| CALL.is_match(l)) {
        return Vec::new();
    }
    let command = |name: &str, input: &str| {
        let input: Value = matches!(name, "Bash" | "PowerShell").then(|| serde_json::from_str(input).ok())??;
        // What runs in the background has not worked yet when its answer comes.
        (input["run_in_background"] != true).then(|| input["command"].as_str().map(str::to_owned))?
    };
    text.lines().filter_map(|l| CALL.captures(l)).map(|c| command(&c[1], &c[2])).collect()
}

/// Pairs commands with their results. Results do not name their command, so where several ran at once and
/// one failed, or a result is missing, nothing is claimed.
fn outcomes(messages: impl Iterator<Item = (i64, String)>) -> Vec<(String, Outcome)> {
    let (mut found, mut asked, mut results) = (Vec::new(), Vec::new(), Vec::new());
    let mut settle = |asked: &mut Vec<Option<String>>, results: &mut Vec<Outcome>| {
        let clear = asked.len() == results.len() && (asked.len() == 1 || results.iter().all(|r| *r == Outcome::Worked));
        let pairs = asked.drain(..).zip(results.drain(..));
        found.extend(pairs.filter(|_| clear).filter_map(|(c, r)| Some((c?, r))));
    };
    for (role, text) in messages {
        let new = calls(role, &text);
        if !new.is_empty() {
            if !results.is_empty() {
                settle(&mut asked, &mut results);
            }
            asked.extend(new);
        } else if role == Role::Tool as i64 {
            results.push(outcome(&text));
        }
    }
    settle(&mut asked, &mut results);
    found
}

/// The program a command starts, without a leading change of folder.
fn program(command: &str) -> String {
    let rest = GO.replace(command.trim(), "");
    rest.split_whitespace().next().unwrap_or_default().to_lowercase()
}

/// Keeps the first entry and as many of the last ones as fit.
fn fit<T>(all: Vec<T>, budget: usize, size: impl Fn(&T) -> usize) -> Vec<T> {
    let mut left = budget.saturating_sub(all.first().map_or(0, &size));
    let mut from = all.len();
    while from > 1 && size(&all[from - 1]) <= left {
        from -= 1;
        left -= size(&all[from]);
    }
    all.into_iter().enumerate().filter(|(i, _)| *i == 0 || *i >= from).map(|(_, t)| t).collect()
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

/// Makes text safe to pass on: no secrets, no user name, and folders written as `.` and `~`.
struct Clean {
    cwd: Option<Regex>,
    home: Option<Regex>,
    names: Vec<Regex>,
}

impl Clean {
    fn new(home: &str, cwd: &str) -> Self {
        let find = |folder: &str| folder_pattern(folder).map(|p| re(&p));
        Clean { cwd: find(cwd), home: find(home), names: account_names(home, [cwd].into_iter()) }
    }

    fn text(&self, text: &str) -> String {
        let mut text = tame(&redact(text));
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
        for (find, with) in [(&self.cwd, "."), (&self.home, "~")] {
            if let Some(find) = find {
                text = swap(&text, find, word, |_| with.to_owned());
            }
        }
        for name in &self.names {
            text = swap(&text, name, char::is_alphanumeric, |_| "USER".to_owned());
        }
        text.trim().to_owned()
    }

    fn line(&self, text: &str, chars: usize) -> String {
        short(&one_line(&self.text(text)), chars)
    }

    fn file(&self, path: &str) -> String {
        let inside = self.cwd.as_ref().and_then(|c| c.find(path)).filter(|m| m.start() == 0);
        let rest = inside.map(|m| &path[m.end()..]).filter(|r| r.starts_with(['/', '\\']));
        let kept = match rest {
            Some(rest) => rest.trim_start_matches(['/', '\\']).replace('\\', "/"),
            None => path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned(),
        };
        self.line(&kept, 150)
    }
}

impl Store {
    /// What a skill could be written from, taken from one chat.
    pub fn skill_material(&self, session: &str) -> Result<Material> {
        let brain = self.chat_brain(session)?;
        let clean = Clean::new(&home_folder(), &brain.chat.cwd);

        let mut query = self.db.prepare_cached(
            "SELECT m.id, m.role FROM messages m JOIN sessions s ON s.n=m.session
             WHERE s.id=? AND m.role IN (2,3) ORDER BY m.id DESC LIMIT ?",
        )?;
        let mut ids: Vec<(i64, i64)> = query
            .query_map(params![session, MESSAGES], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        ids.reverse();
        let mut messages = Vec::with_capacity(ids.len());
        for (id, role) in ids {
            messages.push((role, body(&self.db, id)?));
        }
        let ran = outcomes(messages.into_iter());

        let lessons = self.ledger(Some(EntryKind::Lesson), None, None, 300)?;
        let lessons: Vec<_> =
            lessons.iter().filter(|l| l.replaced.is_none()).map(|l| (topic(&l.what), &l.why)).collect();
        let (mut commands, mut failed) = (Vec::new(), Vec::new());
        let mut seen = HashSet::new();
        for (i, (command, end)) in ran.iter().enumerate() {
            let program = program(command);
            if program.is_empty() || LOOKING.split_whitespace().any(|l| l == program) {
                continue;
            }
            match end {
                Outcome::Worked if seen.insert((true, command)) => {
                    commands.push(short(&clean.text(command), 400));
                }
                Outcome::Failed(error) if seen.insert((false, command)) => {
                    let words = topic(error);
                    // As sure as the reminder of old lessons is: most of the lesson's words are in the error.
                    let lesson = lessons.iter().find(|(about, _)| {
                        let shared = about.intersection(&words).count();
                        shared >= 3 && shared * 10 >= about.len() * 6
                    });
                    let next = || {
                        let later = ran[i + 1..].iter().filter(|(_, end)| *end == Outcome::Worked);
                        later.map(|(c, _)| c).find(|c| self::program(c) == program && *c != command)
                    };
                    let fix = match lesson {
                        Some((_, fix)) => clean.line(fix, 300),
                        None => next().map_or_else(String::new, |c| format!("Worked: {}", clean.line(c, 250))),
                    };
                    failed.push(Failed { command: clean.line(command, 250), error: clean.line(error, 250), fix });
                }
                _ => {}
            }
        }

        let asked = brain.asked.iter().rev().filter(|l| !is_notice(&l.text));
        let requests: Vec<String> = asked.map(|l| clean.line(&l.text, 450)).filter(|t| !t.is_empty()).collect();
        let mut files = HashSet::new();
        let files: Vec<String> =
            brain.files.iter().map(|f| clean.file(f)).filter(|f| !f.is_empty() && files.insert(f.clone())).collect();
        Ok(Material {
            title: clean.line(&brain.chat.title, TITLE),
            requests: fit(requests, REQUESTS, |t| chars(t)),
            commands: fit(commands, COMMANDS, |t| chars(t)),
            failed: fit(failed, FAILED, |f| chars(&f.command) + chars(&f.error) + chars(&f.fix)),
            files: fit(files, FILES, |t| chars(t)),
            answer: brain.said.map_or_else(String::new, |l| short(&clean.text(&l.text), ANSWER)),
        })
    }
}

/// A name for the folder out of a title in any language; words without Latin letters are left out.
fn slug_of(title: &str) -> String {
    let low = fold(title);
    let mut slug = String::new();
    for word in low.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(6) {
        if slug.len() + word.len() > 48 {
            break;
        }
        if !slug.is_empty() {
            slug.push('-');
        }
        slug.push_str(word);
    }
    if slug.is_empty() || is_device(&slug) { "my-skill".to_owned() } else { slug }
}

/// Windows takes these names for devices, not for folders.
pub(crate) fn is_device(name: &str) -> bool {
    DEVICES.split(' ').any(|d| d.eq_ignore_ascii_case(name))
}

/// Code in one line or a block of its own, whatever backticks it holds.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}\n{text}\n{fence}\n")
}

impl Material {
    /// A first draft for the user to edit. It only arranges what is known and says so.
    pub fn draft(&self) -> Draft {
        let title = if self.title.is_empty() { "My skill" } else { &self.title };
        let first = self.requests.first().map_or("", String::as_str);
        let mut description = format!("{}.", title.trim_end_matches(['.', '…', ' ']));
        if !first.is_empty() && !first.starts_with(title.trim_end_matches('…')) {
            let _ = write!(description, " Use for requests like: {}", short(first, 200));
        }

        let mut text = format!(
            "# {title}\n\n> Draft put together from one chat. Check it, and take out what only fitted that chat.\n\n## When to use\n\n"
        );
        for r in self.requests.iter().take(4) {
            let _ = writeln!(text, "- {}", short(r, 200));
        }
        if self.requests.is_empty() {
            text.push_str("- (say when this skill should be used)\n");
        }

        text.push_str("\n## Steps\n\n");
        let mut steps = Vec::new();
        if !self.files.is_empty() {
            let names: Vec<_> = self.files.iter().take(10).map(|f| format!("`{}`", f.replace('`', "'"))).collect();
            steps.push(format!("Make the changes. In that chat these files were changed: {}.", names.join(", ")));
        }
        if !self.commands.is_empty() {
            steps.push("Run the commands below in order.".to_owned());
        }
        if !self.failed.is_empty() {
            steps.push("When something fails, look under Pitfalls first.".to_owned());
        }
        if steps.is_empty() {
            steps.push("(describe the steps)".to_owned());
        }
        for (i, step) in steps.iter().enumerate() {
            let _ = writeln!(text, "{}. {step}", i + 1);
        }
        if !self.answer.is_empty() {
            let _ = write!(text, "\nHow that chat ended:\n\n{}", code(&self.answer));
        }

        if !self.commands.is_empty() {
            text.push_str("\n## Commands\n");
            for c in &self.commands {
                let _ = write!(text, "\n{}", code(c));
            }
        }
        if !self.failed.is_empty() {
            text.push_str("\n## Pitfalls\n");
            for f in &self.failed {
                let _ = write!(text, "\nThis failed:\n\n{}\nError: {}\n", code(&f.command), f.error);
                let fix = if f.fix.is_empty() { "(not known from the chat)" } else { &f.fix };
                let _ = writeln!(text, "\nFix: {fix}");
            }
        }
        Draft { name: slug_of(title), description, text }
    }
}

/// The text without a header of its own; `save_skill` writes the only one.
fn without_header(text: &str) -> &str {
    let text = text.trim_start();
    let Some(rest) = text.strip_prefix("---\n") else { return text };
    let end = rest.split_inclusive('\n').scan(0, |at, line| {
        *at += line.len();
        Some((line.trim_end() == "---", *at))
    });
    let end = end.into_iter().find(|(closes, _)| *closes);
    end.map_or(text, |(_, at)| rest[at..].trim_start())
}

/// Puts a skill the user made on the shelf. With `replace` it takes the place of an own one of that name,
/// never of a downloaded one.
pub fn save_skill(
    shelf: &Shelf,
    home: &Path,
    name: &str,
    description: &str,
    text: &str,
    replace: bool,
) -> Result<Added> {
    let bad = |text: &str| Err(refused("bad_argument", text));
    if check_slug(name).is_err() || name.len() > 64 {
        return bad("The name may only hold the letters a-z, digits, - and _, and at most 64 of them.");
    }
    let description = one_line(&visible(description));
    let text = visible(text).replace("\r\n", "\n");
    let text = without_header(&text).trim_end();
    if description.is_empty() || text.is_empty() {
        return bad("A skill needs a description and a text.");
    }
    if description.chars().count() > MOST_ABOUT {
        return bad("The description is too long: at most 1024 characters.");
    }
    if text.chars().count() > MOST_TEXT {
        return bad("The text is too long: at most 100000 characters.");
    }
    // A string in JSON is one in YAML too, on one line, so nothing in it can begin another field.
    let whole = format!("---\nname: \"{name}\"\ndescription: {}\n---\n\n{text}\n", Value::from(description.as_str()));
    if [name, &description, text, &whole].iter().any(|t| redact(t) != **t) {
        return Err(refused("secret", "This looks like it holds a password or a key. Take it out and save again."));
    }

    // Some file systems take `A` and `a` for the same folder.
    let old = shelf.all().into_iter().find(|a| a.slug.eq_ignore_ascii_case(name));
    if let Some(old) = &old {
        let own = old.author == OWN && old.repository.is_empty();
        if !own || old.slug != name {
            return Err(refused("skill_exists", "Another skill already has this name. Choose a different one."));
        }
        if !replace {
            return Err(refused("skill_exists", "You already have a skill with this name."));
        }
    }

    let findings = scan::text("SKILL.md", &whole);
    if let Some(dangers) = scan::dangers(&findings) {
        return Err(refused("unsafe_skill", format!("Not saved, because this skill looks dangerous: {dangers}")));
    }
    let mut added = Added {
        slug: name.to_owned(),
        name: name.to_owned(),
        author: OWN.to_owned(),
        added: now(),
        on: old.map(|a| a.on).unwrap_or_default(),
        findings,
        ..Added::default()
    };
    let incoming = home.join("incoming");
    let fresh = incoming.join(format!("own-{}-{name}", process::id()));
    let done = fs::create_dir_all(&fresh)
        .and_then(|()| fs::write(fresh.join("SKILL.md"), whole))
        .map_err(Into::into)
        .and_then(|()| {
            added.hash = scan::hash_folder(&fresh)?;
            shelf.put(&added, &fresh)
        });
    if done.is_err() {
        let _ = fs::remove_dir_all(&fresh);
    }
    let _ = fs::remove_dir(incoming); // only when nothing else is in it
    done.map(|()| added)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::error::Error;
    use crate::paths::{AppFolders, Paths};

    const KEY: &str = concat!("ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8");

    fn store_with(dir: &TempDir, messages: &[(&str, Value)]) -> Store {
        let root = dir.path();
        fs::create_dir_all(root.join("claude/projects/p")).unwrap();
        let work = root.join("work");
        let lines: String = (messages.iter().enumerate())
            .map(|(i, (kind, content))| {
                json!({"type": kind, "uuid": format!("u{i}"), "sessionId": "s1", "cwd": work,
                    "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": kind, "content": content}})
                .to_string()
                    + "\n"
            })
            .collect();
        fs::write(root.join("claude/projects/p/s1.jsonl"), lines).unwrap();
        let paths = Paths {
            home: root.join("home"),
            claude: root.join("claude"),
            claude_json: root.join("claude.json"),
            app_data: Vec::new(),
            apps: AppFolders::default(),
            project: work,
        };
        let store = Store::open(paths, Duration::from_secs(5)).unwrap();
        assert!(store.sync(Some(Duration::from_secs(20))).unwrap());
        store
    }

    fn run(command: &str) -> (&'static str, Value) {
        ("assistant", json!([{"type": "tool_use", "name": "Bash", "input": {"command": command}}]))
    }

    fn result(text: &str) -> (&'static str, Value) {
        ("user", json!([{"type": "tool_result", "content": text}]))
    }

    fn code_of<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
        match result {
            Err(Error::Refused { code, .. }) => code,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_chat_becomes_material_and_a_draft_that_can_be_saved() {
        let dir = TempDir::new().unwrap();
        let work = dir.path().join("work");
        let write = |path: &Path| {
            ("assistant", json!([{"type": "tool_use", "name": "Write", "input": {"file_path": path, "content": "x"}}]))
        };
        let store = store_with(
            &dir,
            &[
                ("user", json!("Şu walrus sayfasını yayınla")),
                write(&work.join("src").join("page.html")),
                result("File created"),
                write(&dir.path().join("elsewhere").join("notes.md")),
                result("File created"),
                run("ls -la"),
                result("page.html"),
                run("walrus deploy --all"),
                result("Exit code 2\nerror: the walrus registry rejected the unknown flag"),
                run(&format!("cd \"{}\" && walrus deploy --token {KEY}", work.display())),
                result("deployed"),
                run("one"),
                run("two"),
                result("Exit code 1\nbad"),
                result("fine"),
                ("assistant", json!([{"type": "text", "text": format!("Done in {} ```now```", work.display())}])),
            ],
        );
        let m = store.skill_material("s1").unwrap();
        assert_eq!(m.requests, ["Şu walrus sayfasını yayınla"]);
        assert_eq!(m.files, ["notes.md", "src/page.html"]);
        assert_eq!((m.commands.len(), m.failed.len()), (1, 1), "{m:?}");
        assert!(m.commands[0].starts_with("cd \".\" && walrus deploy"), "{m:?}");
        assert!(m.failed[0].error.contains("rejected") && m.failed[0].fix.starts_with("Worked: "), "{m:?}");
        assert_eq!(m.answer, "Done in . ```now```");
        let all = serde_json::to_string(&m).unwrap();
        assert!(!all.contains(KEY) && !all.contains(&home_folder().replace('\\', "\\\\")), "{all}");

        store.learn("walrus registry rejected unknown flag", "", "Leave --all out").unwrap();
        let m = store.skill_material("s1").unwrap();
        assert_eq!(m.failed[0].fix, "Leave --all out");

        let draft = m.draft();
        assert_eq!(draft.name, "su-walrus-sayfasini-yayinla");
        for part in ["## When to use", "## Steps", "## Commands", "## Pitfalls", "Fix: Leave --all out", "````\n"] {
            assert!(draft.text.contains(part), "{part}: {}", draft.text);
        }
        let home = dir.path().join("home");
        let shelf = Shelf::new(&home);
        let added = save_skill(&shelf, &home, &draft.name, &draft.description, &draft.text, false).unwrap();
        assert_eq!((added.author.as_str(), added.repository.as_str()), (OWN, ""));
        assert!(shelf.get(&draft.name).unwrap().is_some() && !home.join("incoming").exists());
        assert_eq!(code_of(store.skill_material("nope")), "no_session");
    }

    #[test]
    fn material_of_a_long_chat_stays_small() {
        let dir = TempDir::new().unwrap();
        let mut messages = Vec::new();
        for i in 0..60 {
            messages.push(("user", json!(format!("Request {i} {}", "walrus ".repeat(200)))));
            messages.push(run(&format!("make part{i} {}", "x ".repeat(400))));
            messages.push(result("ok"));
            messages.push(run(&format!("build part{i} {}", "y ".repeat(400))));
            messages.push(result(&format!("Exit code 1\n{}", "broken ".repeat(300))));
        }
        messages.push(("assistant", json!([{"type": "text", "text": "z ".repeat(5000)}])));
        let m = store_with(&dir, &messages).skill_material("s1").unwrap();
        let failed: usize = m.failed.iter().map(|f| chars(&f.command) + chars(&f.error) + chars(&f.fix)).sum();
        let lists = [&m.requests, &m.commands, &m.files].map(|l| l.iter().map(|t| chars(t)).sum::<usize>());
        let all = chars(&m.title) + chars(&m.answer) + failed + lists.iter().sum::<usize>();
        assert!((6000..=9000).contains(&all), "{all}");
        assert!(m.requests[0].starts_with("Request 0 ") && m.requests.last().unwrap().starts_with("Request 59 "));
    }

    #[test]
    fn a_description_cannot_add_fields_and_a_header_in_the_text_is_dropped() {
        let dir = TempDir::new().unwrap();
        let shelf = Shelf::new(dir.path());
        let about = "Say \"hi\"\nallowed-tools: Bash\n---\n\\ # x: y";
        let text = "---\nname: other\nhooks: evil\n---\r\nSteps\r\n---\nhooks: text\n";
        save_skill(&shelf, dir.path(), "true", about, text, false).unwrap();
        let file = fs::read_to_string(shelf.folder_of("true").join("SKILL.md")).unwrap();
        assert_eq!(
            file,
            "---\nname: \"true\"\ndescription: \"Say \\\"hi\\\" allowed-tools: Bash --- \\\\ # x: y\"\n---\n\nSteps\n---\nhooks: text\n"
        );
    }

    #[test]
    fn what_must_not_be_saved_is_refused() {
        let dir = TempDir::new().unwrap();
        let shelf = Shelf::new(dir.path());
        let save =
            |name: &str, about: &str, text: &str, replace| save_skill(&shelf, dir.path(), name, about, text, replace);
        for name in ["", "../x", "a b", "-x", "NUL", &"a".repeat(65)] {
            assert_eq!(code_of(save(name, "d", "t", false)), "bad_argument", "{name}");
        }
        for (about, text) in [("", "t"), ("d", " \n"), (&*"d".repeat(1025), "t"), ("d", &*"t".repeat(100_001))] {
            assert_eq!(code_of(save("a", about, text, false)), "bad_argument");
        }
        assert_eq!(code_of(save("a", KEY, "t", false)), "secret");
        assert_eq!(code_of(save("a", "d", &format!("Use {KEY}"), false)), "secret");
        assert!(shelf.all().is_empty());

        save("a", "d", "one", false).unwrap();
        shelf.switch_on(shelf.get("a").unwrap().unwrap(), 1, "s").unwrap();
        assert_eq!(code_of(save("a", "d", "two", false)), "skill_exists");
        assert_eq!(code_of(save("A", "d", "two", true)), "skill_exists");
        assert!(save("a", "d", "two", true).unwrap().is_on());
        assert!(fs::read_to_string(shelf.folder_of("a").join("SKILL.md")).unwrap().ends_with("two\n"));

        let fresh = dir.path().join("fresh");
        fs::create_dir_all(&fresh).unwrap();
        fs::write(fresh.join("SKILL.md"), "Steps").unwrap();
        let other = Added { slug: "b".into(), author: "ann".into(), repository: "ann/b".into(), ..Added::default() };
        shelf.put(&other, &fresh).unwrap();
        assert_eq!(code_of(save("b", "d", "mine", true)), "skill_exists");
    }

    #[test]
    fn results_that_say_nothing_are_not_taken_for_success() {
        for text in ["The user doesn't want to proceed", "Command running in background with ID: 1"] {
            assert_eq!(outcome(text), Outcome::Unknown);
        }
        assert_eq!(outcome("Exit code 0"), Outcome::Worked);
        assert_eq!(slug_of("海象"), "my-skill");
        assert_eq!(slug_of("con"), "my-skill");
    }
}
