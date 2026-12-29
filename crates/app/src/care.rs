// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window shows beside the archive itself: proposed rules, stale notes, work put off, private folders, chats
//! from elsewhere, summaries and skills made from finished work.

use std::path::{Path, PathBuf};

use antimatter_core::craft::{Draft, save_skill};
use antimatter_core::error::Result;
use antimatter_core::habits::Habit;
use antimatter_core::import_chats::Imported;
use antimatter_core::open_ends::OpenEnd;
use antimatter_core::scan::{Installed, Kind};
use antimatter_core::shelf::Shelf;
use antimatter_core::stale::Stale;
use antimatter_core::summary::Words;
use antimatter_core::timeline::read_date;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::commands::{Answer, Desktop, ask, open};

fn path_of(chosen: Option<FilePath>) -> Option<PathBuf> {
    chosen.and_then(|f| f.into_path().ok())
}

#[tauri::command]
pub async fn habits(desk: Desktop<'_>) -> Answer<Vec<Habit>> {
    ask(desk, |s| s.habits()).await
}

#[tauri::command]
pub async fn habit_accept(desk: Desktop<'_>, id: i64, text: String) -> Answer<usize> {
    ask(desk, move |s| s.accept_habit(id, &text)).await
}

#[tauri::command]
pub async fn habit_dismiss(desk: Desktop<'_>, id: i64) -> Answer<()> {
    ask(desk, move |s| s.dismiss_habit(id)).await
}

#[tauri::command]
pub async fn stale(desk: Desktop<'_>) -> Answer<Vec<Stale>> {
    ask(desk, |s| s.stale()).await
}

#[tauri::command]
pub async fn stale_right(desk: Desktop<'_>, key: String) -> Answer<()> {
    ask(desk, move |s| s.still_right(&key)).await
}

#[tauri::command]
pub async fn open_ends(desk: Desktop<'_>) -> Answer<Vec<OpenEnd>> {
    ask(desk, |s| s.open_ends()).await
}

#[tauri::command]
pub async fn open_end_close(desk: Desktop<'_>, key: String) -> Answer<()> {
    ask(desk, move |s| s.close_end(&key)).await
}

#[tauri::command]
pub async fn private_folders(desk: Desktop<'_>) -> Answer<Vec<String>> {
    ask(desk, |s| s.private_folders()).await
}

/// Lets the user choose a folder that is not archived from now on. `None` when nothing was chosen.
#[tauri::command]
pub async fn private_folder_add(app: AppHandle, desk: Desktop<'_>) -> Answer<Option<Vec<String>>> {
    ask(desk, move |s| {
        let Some(folder) = path_of(app.dialog().file().blocking_pick_folder()) else { return Ok(None) };
        s.set_private_folder(&folder.to_string_lossy(), true).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn private_folder_remove(desk: Desktop<'_>, folder: String) -> Answer<Vec<String>> {
    ask(desk, move |s| s.set_private_folder(&folder, false)).await
}

/// Lets the user choose an export and takes its chats in. `None` when nothing was chosen.
#[tauri::command]
pub async fn import_chats(app: AppHandle, desk: Desktop<'_>) -> Answer<Option<Imported>> {
    ask(desk, move |s| {
        let chosen = app.dialog().file().add_filter("ZIP, JSON", &["zip", "json"]).blocking_pick_file();
        path_of(chosen).map(|file| s.import_chats(&file)).transpose()
    })
    .await
}

/// Writes the summary as one page where the user wants it, and shows it. `None` when no place was chosen.
#[tauri::command]
pub async fn summary_save(
    app: AppHandle,
    desk: Desktop<'_>,
    first: Option<String>,
    days: u32,
    words: Words,
) -> Answer<Option<String>> {
    ask(desk, move |s| {
        let first = first.as_deref().map(read_date).transpose()?;
        let summary = s.summary(first, days)?;
        let name = format!("antimatter-{}.html", summary.from);
        let dialog = app.dialog().file().set_file_name(name).add_filter("HTML", &["html"]);
        let Some(path) = path_of(dialog.blocking_save_file()) else { return Ok(None) };
        std::fs::write(&path, summary.page(&words))?;
        show(&path)?;
        Ok(Some(path.display().to_string()))
    })
    .await
}

/// Only a page this window has just written is opened.
fn show(page: &Path) -> Result<()> {
    if page.extension().is_some_and(|e| e.eq_ignore_ascii_case("html")) { open(page) } else { Ok(()) }
}

#[tauri::command]
pub async fn skill_draft(desk: Desktop<'_>, id: String) -> Answer<Draft> {
    ask(desk, move |s| Ok(s.skill_material(&id)?.draft())).await
}

#[tauri::command]
pub async fn skill_save(
    desk: Desktop<'_>,
    name: String,
    description: String,
    text: String,
    replace: bool,
) -> Answer<String> {
    ask(desk, move |s| {
        let home = &s.paths.home;
        let made = save_skill(&Shelf::new(home), home, &name, &description, &text, replace)?;
        s.sync_catalog()?;
        Ok(made.slug)
    })
    .await
}

/// Every installed skill and MCP server with what is odd in it and whether it changed.
#[tauri::command]
pub async fn installed_check(desk: Desktop<'_>) -> Answer<Vec<Installed>> {
    ask(desk, |s| s.check_installed()).await
}

#[tauri::command]
pub async fn installed_trust(desk: Desktop<'_>, kind: Kind, name: String) -> Answer<()> {
    ask(desk, move |s| s.trust_installed(kind, &name)).await
}
