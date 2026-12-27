//! Claude Code hooks. Whatever goes wrong here, the session goes on.

use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use antimatter_core::error::Result;
use antimatter_core::ingest::{MARK, read_line};
use antimatter_core::paths::{Paths, project_key};
use antimatter_core::store::Store;
use antimatter_core::text::{head, tame, when};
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
    if event == "PreCompact" {
        // Said first: the summary must get its instructions even when archiving takes too long.
        let _ = writeln!(out, "{}", say::keep(field(&data, "session_id"))).and_then(|()| out.flush());
    }
    let text = answer(paths, event, &data).unwrap_or_else(|e| {
        eprintln!("antimatter: hook {event}: {e}");
        let lost = format!("{}\n\nThe archive cannot be read right now: {e}", say::rules(&paths.home));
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

fn answer(paths: &Paths, event: &str, data: &Value) -> Result<String> {
    if !matches!(event, "SessionStart" | "PreCompact" | "UserPromptSubmit" | "PostToolUseFailure") {
        return Ok(String::new());
    }
    let mut paths = paths.clone();
    if std::env::var_os("CLAUDE_PROJECT_DIR").is_none_or(|v| v.is_empty()) && !field(data, "cwd").is_empty() {
        paths.project = field(data, "cwd").into();
    }
    let project = project_key(&paths.project);
    let (session, store) = (field(data, "session_id"), Store::open(paths, PATIENCE)?);
    match event {
        "UserPromptSubmit" => recall(&store, session, &project, field(data, "prompt")),
        "PostToolUseFailure" => lessons(&store, session, field(data, "error")),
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

/// An error that was solved before comes with its solution.
fn lessons(store: &Store, session: &str, error: &str) -> Result<String> {
    let found = store.lessons_for(session, error)?;
    if found.is_empty() {
        return Ok(String::new());
    }
    let lines: Vec<String> = found.iter().map(|e| say::entry(e, 1500)).collect();
    Ok(format!("An error like this one was solved before. {}\n\n{}", say::RECORDS, lines.join("\n\n")))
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
    Ok(format!(
        "The archive has records that may matter for this request. {} Full text: context_read(id).\n{}",
        say::RECORDS,
        lines.join("\n")
    ))
}
