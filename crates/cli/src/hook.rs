// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Claude Code hooks. Whatever goes wrong here, the session goes on.

use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use antimatter_core::error::Result;
use antimatter_core::guard;
use antimatter_core::ingest::{MARK, read_line};
use antimatter_core::paths::{Paths, project_key};
use antimatter_core::store::Store;
use antimatter_core::text::{clip, head, one_line, tame, when};
use serde_json::{Value, json};

use crate::say;

/// Claude Code moves hook output of more than 10,000 characters into a file.
const ROOM: usize = 9000;
const PATIENCE: Duration = Duration::from_secs(1);

pub fn run(paths: &Paths) {
    let mut input = Vec::new();
    if let Err(e) = std::io::stdin().read_to_end(&mut input) {
        eprintln!("antimatter: hook input could not be read: {e}");
        return;
    }
    let Some(data) = read_line(&input) else {
        eprintln!("antimatter: hook input is not JSON");
        return;
    };
    let event = data["hook_event_name"].as_str().unwrap_or_default();
    let mut out = std::io::stdout().lock();
    if event == "PreCompact" && is_kept(paths, &data) {
        // Said first: the summary must get its instructions even when archiving takes too long.
        let _ = writeln!(out, "{}", say::keep(field(&data, "session_id"))).and_then(|()| out.flush());
    }
    let text = answer(paths, event, &data).unwrap_or_else(|e| {
        eprintln!("antimatter: hook {event}: {e}");
        let lost = format!("The Antimatter archive cannot be read right now: {e}");
        if event == "SessionStart" { lost } else { String::new() }
    });
    if !text.is_empty() {
        let text = tame(head(&format!("{MARK} {text}"), ROOM));
        let reply = json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}});
        let _ = writeln!(out, "{reply}");
    }
}

fn field<'a>(data: &'a Value, key: &str) -> &'a str {
    data[key].as_str().unwrap_or_default()
}

/// Whether this chat is archived. A summary that relies on an archive without it would lose the details.
/// If the archive cannot be asked, it most likely is.
fn is_kept(paths: &Paths, data: &Value) -> bool {
    let left_out = || -> Result<bool> {
        let store = Store::open(paths.clone(), PATIENCE)?;
        Ok(store.is_paused()? || store.is_private(field(data, "session_id"), field(data, "cwd"))?)
    };
    !left_out().unwrap_or(false)
}

fn answer(paths: &Paths, event: &str, data: &Value) -> Result<String> {
    if !matches!(event, "SessionStart" | "PreCompact" | "UserPromptSubmit" | "PreToolUse" | "PostToolUseFailure") {
        return Ok(String::new());
    }
    let mut paths = paths.clone();
    if std::env::var_os("CLAUDE_PROJECT_DIR").is_none_or(|v| v.is_empty()) && !field(data, "cwd").is_empty() {
        paths.project = field(data, "cwd").into();
    }
    let project = project_key(&paths.project);
    let session = field(data, "session_id");
    let command = field(&data["tool_input"], "command");
    // Runs before every command, so a command without a past ends here, without opening the store.
    if event == "PreToolUse" && !guard::failed_before(&paths, &project, command)? {
        return Ok(String::new());
    }
    let store = Store::open(paths, PATIENCE)?;
    if store.is_private(session, field(data, "cwd"))? {
        return Ok(if event == "SessionStart" { say::PRIVATE.to_owned() } else { String::new() });
    }
    match event {
        "PreToolUse" => warning(&store, session, &project, command),
        "UserPromptSubmit" => recall(&store, session, &project, field(data, "prompt")),
        "PostToolUseFailure" => {
            let error = field(data, "error");
            if !command.is_empty()
                && matches!(field(data, "tool_name"), "Bash" | "PowerShell")
                && data["is_interrupt"] != true
                && let Err(e) = store.note_failure(session, &project, field(data, "cwd"), command, error)
            {
                eprintln!("antimatter: {e}"); // only means that the next chat is not warned
            }
            lessons(&store, session, error)
        }
        "PreCompact" => {
            catch_up(&store, Path::new(field(data, "transcript_path")), Duration::from_secs(40));
            Ok(String::new())
        }
        _ => {
            catch_up(&store, Path::new(field(data, "transcript_path")), Duration::from_secs(5));
            if field(data, "source") != "compact" {
                return say::at_start(&store, session, &project);
            }
            if let Err(e) = store.clear_recalled(session) {
                eprintln!("antimatter: {e}"); // only means that some records are not offered again
            }
            say::after_compaction(&store, session)
        }
    }
}

/// Archives this session up to its last line. What fails here is done later by the server.
fn catch_up(store: &Store, transcript: &Path, budget: Duration) {
    let start = Instant::now();
    while transcript.is_file() && start.elapsed() < budget {
        match store.sync_batch(transcript) {
            Ok(true) => {}
            Ok(false) => return,
            Err(e) => {
                eprintln!("antimatter: {e}");
                return;
            }
        }
    }
}

/// Said before a command that failed in the past. It only informs: the command is not stopped.
fn warning(store: &Store, session: &str, project: &str, command: &str) -> Result<String> {
    let Some(past) = store.warning(session, project, command)? else { return Ok(String::new()) };
    let mut out = format!(
        "This command failed here before ({} times, last {}): {}\n{}",
        past.times,
        when(past.ts),
        clip(&one_line(&past.error), 400),
        say::RECORDS
    );
    for lesson in &past.lessons {
        out.push_str("\n\n");
        out.push_str(&say::entry(lesson, 600));
    }
    Ok(out)
}

/// An error that was solved before comes with its solution.
fn lessons(store: &Store, session: &str, error: &str) -> Result<String> {
    let found = store.lessons_for(session, error)?;
    if found.is_empty() {
        return Ok(String::new());
    }
    let lines: Vec<String> = found.iter().map(|e| say::entry(e, 600)).collect();
    Ok(format!("This error was solved before. {}\n\n{}", say::RECORDS, lines.join("\n\n")))
}

fn recall(store: &Store, session: &str, project: &str, prompt: &str) -> Result<String> {
    let found = store.recall(session, project, prompt)?;
    if found.is_empty() {
        return Ok(String::new());
    }
    let kinds = store.kinds_of(&found.iter().map(|(hit, _)| hit.id).collect::<Vec<_>>())?;
    let lines: Vec<String> = found
        .iter()
        .map(|(hit, piece)| {
            let kind = kinds.get(&hit.id).map_or(hit.role.name(), |k| k.name());
            format!("#{} · {} · {kind}: {piece}", hit.id, when(hit.ts))
        })
        .collect();
    Ok(format!("Earlier records on this. {} Whole: context_read(id).\n{}", say::RECORDS, lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_does_not_rely_on_an_archive_without_the_chat() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let paths = Paths {
            home: root.join("home"),
            claude: root.join("claude"),
            claude_json: root.join("claude.json"),
            app_data: Vec::new(),
            apps: antimatter_core::paths::AppFolders::default(),
            project: root.join("work"),
        };
        let store = Store::open(paths.clone(), PATIENCE).unwrap();
        let work = root.join("work").to_string_lossy().into_owned();
        let data = json!({"session_id": "s", "cwd": work});
        assert!(is_kept(&paths, &data));
        store.set_private_folder(&work, true).unwrap();
        assert!(!is_kept(&paths, &data));
        store.set_private_folder(&work, false).unwrap();
        store.set_setting("paused", Some("1")).unwrap();
        assert!(!is_kept(&paths, &data));
    }
}
