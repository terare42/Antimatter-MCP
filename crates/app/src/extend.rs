// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two places of the window: MCP servers from the public registry, and the map of a project folder.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use antimatter_core::apps::App;
use antimatter_core::error::Error;
use antimatter_core::map::{Described, Map, Overview};
use antimatter_core::servers::{self, AddedServer, How, Key};
use antimatter_net::servers::{self as registry, Found};
use serde::Serialize;

use crate::commands::{Answer, Desktop, run};

/// How many servers a search shows, how many files the picture has, and how many answers a question gets.
const SERVERS: usize = 12;
const FILES: usize = 40;
const ANSWERS: usize = 6;

/// One server as the window shows it, before anything is written.
#[derive(Serialize)]
pub struct Offer {
    origin: String,
    version: String,
    about: String,
    repository: String,
    /// The code of why it cannot be added.
    problem: Option<&'static str>,
    name: String,
    /// The whole command or the address, exactly as it would be written.
    runs: String,
    address: bool,
    keys: Vec<Key>,
}

impl From<Found> for Offer {
    fn from(found: Found) -> Self {
        let Found { origin, version, about, repository, server } = found;
        let (problem, name, runs, address, keys) = match server {
            Ok(s) => (None, s.name, s.how.shown(), matches!(s.how, How::Address(_)), s.keys),
            Err(code) => (Some(code), String::new(), String::new(), false, Vec::new()),
        };
        Self { origin, version, about, repository, problem, name, runs, address, keys }
    }
}

#[tauri::command]
pub async fn servers_find(desk: Desktop<'_>, query: String) -> Answer<Vec<Offer>> {
    run(desk, move |_| Ok(registry::find(&query, SERVERS)?.into_iter().map(Offer::from).collect())).await
}

#[tauri::command]
pub async fn servers_added(desk: Desktop<'_>) -> Answer<Vec<AddedServer>> {
    run(desk, |desk| servers::added(&desk.paths)).await
}

/// `shown` is what the user saw. The registry is asked again, and anything else is not written.
#[tauri::command]
pub async fn server_add(
    desk: Desktop<'_>,
    origin: String,
    app: String,
    shown: String,
    keys: BTreeMap<String, String>,
) -> Answer<()> {
    run(desk, move |desk| {
        let app = App::from_id(&app)?;
        let server = registry::get(&origin)?
            .server
            .map_err(|code| Error::Refused { code, text: "This server cannot be added from here.".into() })?;
        if server.how.shown() != shown {
            return Err(Error::Refused {
                code: "server_changed",
                text: "The registry changed this server in the meantime.".into(),
            });
        }
        servers::add(&desk.paths, app, &server, &keys)
    })
    .await
}

#[tauri::command]
pub async fn server_remove(desk: Desktop<'_>, app: String, name: String) -> Answer<()> {
    run(desk, move |desk| servers::remove(&desk.paths, App::from_id(&app)?, &name)).await
}

/// The map on screen: a question about it does not read the whole folder again.
static LAST: Mutex<Option<(String, Map)>> = Mutex::new(None);

#[tauri::command]
pub async fn project_map(desk: Desktop<'_>, folder: String) -> Answer<Overview> {
    run(desk, move |_| {
        let map = Map::of(Path::new(&folder))?;
        let overview = map.overview(FILES);
        *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some((folder, map));
        Ok(overview)
    })
    .await
}

#[tauri::command]
pub async fn map_about(desk: Desktop<'_>, folder: String, words: String) -> Answer<Vec<Described>> {
    run(desk, move |_| {
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((of, map)) = &*last
            && *of == folder
        {
            return Ok(map.about(&words, ANSWERS));
        }
        let map = Map::of(Path::new(&folder))?;
        let found = map.about(&words, ANSWERS);
        *last = Some((folder, map));
        Ok(found)
    })
    .await
}
