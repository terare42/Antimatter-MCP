// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The settings page's side of Gemini: who is signed in, with what, and which conversations are kept.

use antimatter_core::error::Error;
use antimatter_net::gemini::{self, Way};
use serde::Serialize;

use crate::commands::{Answer, Desktop, ask, open, run};

#[derive(Serialize)]
pub struct Account {
    /// Whether Google's own program is installed.
    program: bool,
    signed_in: bool,
    /// Where the API key comes from: `keychain` or `environment`.
    key: Option<&'static str>,
    /// What the user chose, and what is used when nothing was chosen.
    chosen: Option<&'static str>,
    way: Option<&'static str>,
    model: Option<String>,
}

#[derive(Serialize)]
pub struct Talk {
    id: String,
    title: String,
    /// Milliseconds, as everywhere in the window.
    ts: i64,
    turns: u64,
}

fn way(id: &str) -> Result<Way, Error> {
    Way::from_id(id).ok_or(Error::Refused { code: "gemini_way", text: format!("Unknown way: {id}") })
}

#[tauri::command]
pub async fn gemini_state(desk: Desktop<'_>) -> Answer<Account> {
    ask(desk, |s| {
        let now = gemini::state(s)?;
        Ok(Account {
            program: now.program,
            signed_in: now.signed_in,
            key: now.key.map(|k| k.id()),
            chosen: now.chosen.map(Way::id),
            way: now.way.map(Way::id),
            model: now.model,
        })
    })
    .await
}

#[tauri::command]
pub async fn gemini_way(desk: Desktop<'_>, id: String) -> Answer<()> {
    ask(desk, move |s| gemini::choose_way(s, Some(way(&id)?))).await
}

#[tauri::command]
pub async fn gemini_models(desk: Desktop<'_>, id: String) -> Answer<Vec<String>> {
    run(desk, move |_| gemini::models(way(&id)?)).await
}

#[tauri::command]
pub async fn gemini_model(desk: Desktop<'_>, id: String, model: Option<String>) -> Answer<()> {
    ask(desk, move |s| gemini::choose_model(s, way(&id)?, model.as_deref())).await
}

/// Keeps the key in the system's keychain, or removes it. It is never handed back to the window.
#[tauri::command]
pub async fn gemini_key(desk: Desktop<'_>, key: Option<String>) -> Answer<()> {
    run(desk, move |_| gemini::keep_key(key.as_deref())).await
}

/// Starts Google's own program, which opens the browser. It answers before the user is done there.
#[tauri::command]
pub async fn gemini_sign_in(desk: Desktop<'_>) -> Answer<()> {
    run(desk, |_| gemini::sign_in()).await
}

#[tauri::command]
pub async fn gemini_sign_out(desk: Desktop<'_>) -> Answer<()> {
    run(desk, |_| gemini::sign_out()).await
}

#[tauri::command]
pub async fn gemini_chats(desk: Desktop<'_>) -> Answer<Vec<Talk>> {
    run(desk, |desk| {
        let chats = gemini::chats(&desk.paths)?;
        Ok(chats.into_iter().map(|c| Talk { id: c.id, title: c.title, ts: c.ts * 1000, turns: c.turns }).collect())
    })
    .await
}

#[tauri::command]
pub async fn gemini_delete(desk: Desktop<'_>, id: String) -> Answer<()> {
    run(desk, move |desk| gemini::delete_chat(&desk.paths, &id)).await
}

/// Opens one of two fixed pages in the browser. The window says which, never an address.
#[tauri::command]
pub async fn gemini_page(desk: Desktop<'_>, key: bool) -> Answer<()> {
    run(desk, move |_| open(if key { gemini::KEY_PAGE } else { gemini::PROGRAM_PAGE })).await
}
