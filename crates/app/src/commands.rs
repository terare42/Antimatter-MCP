// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everything the window can ask for. Each runs off the UI thread and answers with data or a [`Trouble`].

use std::sync::Arc;

use antimatter_core::apps::{self, App, Link};
use antimatter_core::brain::Brain;
use antimatter_core::catalog::Entry;
use antimatter_core::error::{Error, Result};
use antimatter_core::ledger::{self, EntryKind};
use antimatter_core::search::{Matches, Query, Spelling};
use antimatter_core::shield::Shield;
use antimatter_core::store::{GENERAL, Store};
use antimatter_core::text::snippet;
use antimatter_core::timeline::{Timeline, read_date};
use antimatter_core::usage::Usage;
use antimatter_core::view::{Chat, ChatBrain, Line, Note, Overview};
use antimatter_net::update::Source;
use serde::Serialize;
use tauri::ipc::Invoke;
use tauri::{AppHandle, State, Wry};

use crate::desk::{Desk, Progress};
use crate::{care, extend, gemini, storage};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RESULTS: usize = 60;
const SNIPPET: usize = 300;
const ENTRIES: usize = 200;

pub type Desktop<'a> = State<'a, Arc<Desk>>;
pub type Answer<T> = std::result::Result<T, Trouble>;

/// `code` lets the window use its own wording; `text` is for causes it does not know.
#[derive(Debug, Serialize)]
pub struct Trouble {
    code: &'static str,
    text: String,
}

impl From<Error> for Trouble {
    fn from(e: Error) -> Self {
        let code = if let Error::Refused { code, .. } = &e { code } else { "failed" };
        Trouble { code, text: e.to_string() }
    }
}

pub async fn run<T: Send + 'static>(
    desk: Desktop<'_>,
    work: impl FnOnce(&Desk) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let desk = Arc::clone(&desk);
    match tauri::async_runtime::spawn_blocking(move || work(&desk)).await {
        Ok(done) => done.map_err(Trouble::from),
        Err(e) => Err(Trouble { code: "failed", text: e.to_string() }),
    }
}

pub async fn ask<T: Send + 'static>(
    desk: Desktop<'_>,
    work: impl FnOnce(&Store) -> Result<T> + Send + 'static,
) -> Answer<T> {
    run(desk, move |desk| desk.with(work)).await
}

#[derive(Serialize)]
struct Start {
    version: &'static str,
    language: String,
    drafts: String,
    general: &'static str,
    /// Whether this is the first start after an update.
    updated: bool,
}

/// Needs no archive, so the window can come up and say what is wrong when the archive cannot be opened.
#[tauri::command]
async fn start(desk: Desktop<'_>) -> Answer<Start> {
    run(desk, |desk| {
        Ok(Start {
            version: VERSION,
            language: desk.language(),
            drafts: desk.drafts()?,
            general: GENERAL,
            updated: desk.finish_update(VERSION),
        })
    })
    .await
}

#[derive(Serialize)]
struct Now {
    #[serde(flatten)]
    archive: Overview,
    /// Whether Claude Code is connected: only its chats are archived.
    connected: bool,
    apps: Vec<Link>,
    outdated: bool,
    folder: String,
}

#[tauri::command]
async fn overview(desk: Desktop<'_>) -> Answer<Now> {
    run(desk, |desk| {
        Ok(Now {
            archive: desk.with(Store::overview)?,
            connected: desk.connected(),
            apps: apps::list(&desk.paths),
            outdated: desk.outdated(),
            folder: desk.paths.home.display().to_string(),
        })
    })
    .await
}

#[tauri::command]
async fn chats(desk: Desktop<'_>, limit: usize) -> Answer<Vec<Chat>> {
    ask(desk, move |s| s.chats(None, limit)).await
}

#[tauri::command]
async fn chat(desk: Desktop<'_>, id: String) -> Answer<ChatBrain> {
    ask(desk, move |s| s.chat_brain(&id)).await
}

#[tauri::command]
async fn strip(desk: Desktop<'_>, id: String) -> Answer<Vec<(i64, i64)>> {
    ask(desk, move |s| s.strip(&id)).await
}

#[tauri::command]
async fn messages(desk: Desktop<'_>, id: String, at: i64, back: bool, role: Option<String>) -> Answer<Vec<Line>> {
    ask(desk, move |s| s.messages(&id, at, back, 40, role.as_deref())).await
}

#[derive(Serialize)]
struct Whole {
    session: String,
    line: Line,
}

#[tauri::command]
async fn message(desk: Desktop<'_>, id: i64) -> Answer<Whole> {
    ask(desk, move |s| s.message(id).map(|(session, line)| Whole { session, line })).await
}

#[derive(Serialize)]
struct Found {
    id: i64,
    ts: i64,
    role: &'static str,
    session: String,
    cwd: String,
    text: String,
}

#[derive(Serialize)]
struct Results {
    words: Vec<String>,
    spellings: Vec<Spelling>,
    synonyms: Vec<Spelling>,
    hits: Vec<Found>,
}

#[tauri::command]
async fn search(desk: Desktop<'_>, text: String, days: Option<f64>, session: Option<String>) -> Answer<Results> {
    ask(desk, move |s| {
        let query = Query { text, everywhere: true, session, days, limit: RESULTS };
        let Matches { words, spellings, synonyms, hits } = s.search(&query)?;
        let hits = hits
            .into_iter()
            .map(|h| Found {
                text: snippet(&h.text, &words, SNIPPET),
                id: h.id,
                ts: h.ts,
                role: h.role.name(),
                session: h.session,
                cwd: h.cwd,
            })
            .collect();
        Ok(Results { words, spellings, synonyms, hits })
    })
    .await
}

#[tauri::command]
async fn notes(desk: Desktop<'_>) -> Answer<Vec<Note>> {
    ask(desk, |s| s.notes(None, 1000)).await
}

/// Changes note `id`, or adds one that every project sees.
#[tauri::command]
async fn note_save(desk: Desktop<'_>, id: Option<i64>, text: String) -> Answer<i64> {
    ask(desk, move |s| match id {
        Some(id) => s.edit_note(id, &text).map(|()| id),
        None => s.save_note("", &text, true),
    })
    .await
}

/// Puts one message or note in the trash.
#[tauri::command]
async fn delete(desk: Desktop<'_>, id: i64) -> Answer<()> {
    ask(desk, move |s| s.trash_message(id).map(drop)).await
}

/// Puts a whole chat in the trash.
#[tauri::command]
async fn forget(desk: Desktop<'_>, id: String) -> Answer<()> {
    ask(desk, move |s| s.trash_session(&id).map(drop)).await
}

/// Counts the records that contain a text.
#[tauri::command]
async fn traces(desk: Desktop<'_>, text: String) -> Answer<usize> {
    ask(desk, move |s| s.find_text(&text).map(|t| t.count)).await
}

/// Deletes all records that contain a text for good, as [`delete`] does. `count` is what [`traces`] said.
#[tauri::command]
async fn purge(desk: Desktop<'_>, text: String, count: usize) -> Answer<bool> {
    ask(desk, move |s| s.forget_text(&text, count).map(|f| f.wiped)).await
}

/// When the archive was last free of secrets.
#[tauri::command]
async fn shield(desk: Desktop<'_>) -> Answer<Option<Shield>> {
    ask(desk, |s| s.shield()).await
}

/// Looks through the whole archive for secrets.
#[tauri::command]
async fn leaks(desk: Desktop<'_>) -> Answer<usize> {
    ask(desk, |s| s.find_leaks().map(|l| l.count)).await
}

#[derive(serde::Serialize)]
struct Masked {
    wiped: bool,
    /// Backups still hold what was hidden in the archive.
    backups: bool,
}

/// Hides the secrets for good. `count` is the number the user agreed to.
#[tauri::command]
async fn mask(desk: Desktop<'_>, count: usize) -> Answer<Masked> {
    ask(desk, move |s| s.mask_leaks(count).map(|f| Masked { wiped: f.wiped, backups: s.has_backups() })).await
}

/// What was done in the `days` days that begin with `first` (YYYY-MM-DD).
#[tauri::command]
async fn timeline(desk: Desktop<'_>, first: String, days: u32) -> Answer<Timeline> {
    ask(desk, move |s| s.timeline(read_date(&first)?, days)).await
}

/// Lessons and decisions of every project.
#[tauri::command]
async fn ledger(desk: Desktop<'_>, query: String, kind: Option<String>) -> Answer<Vec<ledger::Entry>> {
    ask(desk, move |s| {
        let kind = kind.and_then(|k| [EntryKind::Lesson, EntryKind::Decision].into_iter().find(|e| e.name() == k));
        s.ledger(kind, None, Some(&query), 300)
    })
    .await
}

#[tauri::command]
async fn usage(desk: Desktop<'_>, days: u32) -> Answer<Usage> {
    ask(desk, move |s| s.usage(days)).await
}

#[tauri::command]
async fn brain(desk: Desktop<'_>, id: String) -> Answer<Brain> {
    ask(desk, move |s| s.brain(&id)).await
}

#[tauri::command]
async fn brain_save(desk: Desktop<'_>, id: String, text: String, seen: i64) -> Answer<Brain> {
    ask(desk, move |s| s.write_brain(&id, &text, false, Some(seen))).await
}

#[tauri::command]
async fn brain_step(desk: Desktop<'_>, id: String, redo: bool, seen: i64) -> Answer<Brain> {
    ask(desk, move |s| s.step_brain(&id, redo, Some(seen))).await
}

#[derive(Serialize)]
struct Listing {
    total: usize,
    entries: Vec<Entry>,
}

#[tauri::command]
async fn catalog(desk: Desktop<'_>, query: String, kind: Option<String>, off: Option<bool>) -> Answer<Listing> {
    ask(desk, move |s| {
        let mut entries = s.catalog(&query, kind.as_deref())?;
        entries.retain(|e| off.is_none_or(|off| e.off == off));
        let total = entries.len();
        entries.truncate(ENTRIES);
        Ok(Listing { total, entries })
    })
    .await
}

#[tauri::command]
async fn entry(desk: Desktop<'_>, id: i64) -> Answer<(Entry, String)> {
    ask(desk, move |s| s.catalog_entry(id)).await
}

/// Turns archiving (`paused`) or automatic recall (`recall_off`) off and on again.
#[tauri::command]
async fn switch(desk: Desktop<'_>, paused: Option<bool>, recall: Option<bool>) -> Answer<()> {
    ask(desk, move |s| {
        if let Some(paused) = paused {
            s.set_setting("paused", paused.then_some("1"))?;
        }
        if let Some(recall) = recall {
            s.set_setting("recall_off", (!recall).then_some("1"))?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
async fn skip(desk: Desktop<'_>, id: String, skip: bool) -> Answer<()> {
    ask(desk, move |s| s.skip_session(&id, skip)).await
}

#[tauri::command]
async fn backup(desk: Desktop<'_>) -> Answer<String> {
    ask(desk, |s| s.backup().map(|p| p.display().to_string())).await
}

#[tauri::command]
async fn connect(desk: Desktop<'_>, app: String) -> Answer<()> {
    run(desk, move |desk| apps::connect(&desk.paths, App::from_id(&app)?, &desk.shipped()?)).await
}

/// Connects every app found here and returns their names. One that refuses is an error only when none worked.
#[tauri::command]
async fn connect_all(desk: Desktop<'_>) -> Answer<Vec<&'static str>> {
    run(desk, |desk| {
        let done = apps::connect_found(&desk.paths, &desk.shipped()?)?;
        let ready: Vec<_> = done.iter().filter(|(_, result)| result.is_ok()).map(|(app, _)| app.name()).collect();
        match done.into_iter().find_map(|(_, result)| result.err()) {
            Some(e) if ready.is_empty() => Err(e),
            _ => Ok(ready),
        }
    })
    .await
}

#[tauri::command]
async fn disconnect(desk: Desktop<'_>, app: String) -> Answer<()> {
    run(desk, move |desk| apps::disconnect(&desk.paths, App::from_id(&app)?)).await
}

/// Gives every connected app the program that came with this window.
#[tauri::command]
async fn update(desk: Desktop<'_>) -> Answer<()> {
    run(desk, |desk| apps::update(&desk.paths, &desk.shipped()?)).await
}

/// How far the update is that is being downloaded, if there is one.
#[tauri::command]
async fn update_state(desk: Desktop<'_>) -> Answer<Option<Progress>> {
    run(desk, |desk| Ok(desk.progress())).await
}

#[derive(Serialize)]
struct Newer {
    version: String,
    size: u64,
}

/// Looks for a newer version of Antimatter itself. Nothing does this without the user asking.
#[tauri::command]
async fn update_check(desk: Desktop<'_>) -> Answer<Option<Newer>> {
    run(desk, |_| {
        let update = Source::ours()?.check(VERSION)?;
        Ok(update.map(|update| Newer { size: update.size(), version: update.version }))
    })
    .await
}

/// Downloads the newest version, puts it in place and starts the app anew.
#[tauri::command]
async fn update_get(app: AppHandle, desk: Desktop<'_>) -> Answer<()> {
    if run(desk, |desk| desk.fetch_update(VERSION)).await? {
        app.request_restart();
    }
    Ok(())
}

#[tauri::command]
async fn keep_drafts(desk: Desktop<'_>, text: String) -> Answer<()> {
    run(desk, move |desk| desk.keep_drafts(&text)).await
}

#[tauri::command]
async fn keep_language(desk: Desktop<'_>, code: String) -> Answer<()> {
    run(desk, move |desk| desk.keep_language(&code)).await
}

/// Opens Antimatter's own folder, and no other, in the system's file manager.
#[tauri::command]
async fn show_folder(desk: Desktop<'_>) -> Answer<()> {
    run(desk, |desk| open(&desk.paths.home)).await
}

/// Hands a folder or a page to the system. Callers pass only what the program itself knows, nothing from the page.
pub fn open(what: impl AsRef<std::ffi::OsStr>) -> Result<()> {
    let program = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        std::path::Path::new(&root).join("explorer.exe")
    } else if cfg!(target_os = "macos") {
        "/usr/bin/open".into()
    } else {
        "xdg-open".into()
    };
    std::process::Command::new(program).arg(what).spawn()?;
    Ok(())
}

pub fn all() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        start,
        overview,
        chats,
        chat,
        strip,
        messages,
        message,
        search,
        notes,
        note_save,
        delete,
        brain,
        brain_save,
        brain_step,
        catalog,
        entry,
        switch,
        skip,
        forget,
        traces,
        purge,
        shield,
        leaks,
        mask,
        timeline,
        ledger,
        usage,
        backup,
        connect,
        connect_all,
        disconnect,
        update,
        update_state,
        update_check,
        update_get,
        keep_drafts,
        keep_language,
        show_folder,
        storage::trash,
        storage::restore,
        storage::empty_trash,
        storage::compressible,
        storage::compress,
        storage::backups,
        storage::delete_backup,
        storage::restore_backup,
        storage::everything,
        storage::forget_everything,
        gemini::gemini_state,
        gemini::gemini_way,
        gemini::gemini_models,
        gemini::gemini_model,
        gemini::gemini_key,
        gemini::gemini_sign_in,
        gemini::gemini_sign_out,
        gemini::gemini_chats,
        gemini::gemini_delete,
        gemini::gemini_page,
        extend::servers_find,
        extend::servers_added,
        extend::server_add,
        extend::server_remove,
        extend::project_map,
        extend::map_about,
        care::habits,
        care::habit_accept,
        care::habit_dismiss,
        care::stale,
        care::stale_right,
        care::open_ends,
        care::open_end_close,
        care::private_folders,
        care::private_folder_add,
        care::private_folder_remove,
        care::import_chats,
        care::summary_save,
        care::skill_draft,
        care::skill_save,
        care::installed_check,
        care::installed_trust,
    ]
}
