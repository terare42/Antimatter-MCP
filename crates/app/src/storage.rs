// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the settings page does with stored text: trash, shortening, backups, and emptying the archive.

use antimatter_core::backups::Copy;
use antimatter_core::trash::{Restored, Room, Scope, Trashed};

use crate::commands::{Answer, Desktop, ask};

const TRASH: usize = 200;

#[tauri::command]
pub async fn trash(desk: Desktop<'_>) -> Answer<Vec<Trashed>> {
    ask(desk, |s| s.trash(TRASH)).await
}

#[tauri::command]
pub async fn restore(desk: Desktop<'_>, n: i64) -> Answer<Restored> {
    ask(desk, move |s| s.restore(n)).await
}

/// Deletes one entry of the trash for good, or all of them. False while another program still reads the old copy.
#[tauri::command]
pub async fn empty_trash(desk: Desktop<'_>, n: Option<i64>) -> Answer<bool> {
    ask(desk, move |s| s.empty_trash(n).map(|f| f.wiped)).await
}

/// What [`compress`] would shorten, at most, in messages older than so many days.
#[tauri::command]
pub async fn compressible(desk: Desktop<'_>, days: u32) -> Answer<Room> {
    ask(desk, move |s| s.compressible(Scope::Older(days.into()))).await
}

#[tauri::command]
pub async fn compress(desk: Desktop<'_>, days: u32) -> Answer<Room> {
    ask(desk, move |s| s.compress(Scope::Older(days.into()))).await
}

#[tauri::command]
pub async fn backups(desk: Desktop<'_>) -> Answer<Vec<Copy>> {
    ask(desk, |s| s.backups()).await
}

#[tauri::command]
pub async fn delete_backup(desk: Desktop<'_>, name: String) -> Answer<()> {
    ask(desk, move |s| s.delete_backup(&name)).await
}

#[tauri::command]
pub async fn restore_backup(desk: Desktop<'_>, name: String) -> Answer<()> {
    ask(desk, move |s| s.restore_backup(&name).map(drop)).await
}

/// How many records [`forget_everything`] would delete.
#[tauri::command]
pub async fn everything(desk: Desktop<'_>) -> Answer<i64> {
    ask(desk, |s| s.everything()).await
}

/// Backs the archive up, then empties it. The window offers no way without the backup.
#[tauri::command]
pub async fn forget_everything(desk: Desktop<'_>, count: i64) -> Answer<()> {
    ask(desk, move |s| s.forget_everything(count, false).map(drop)).await
}
