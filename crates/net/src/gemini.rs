// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Talks with Google's Gemini for Claude: messages and files go out, answers and files come back.
//!
//! There are two ways, and each user brings their own access:
//!
//! - **Google**: the user's own copy of Google's Antigravity program (`agy`), signed in by the user with
//!   their Google account. Antimatter only starts that program. It never sees or reads the sign-in.
//! - **Key**: the Gemini API with the user's own key, from the environment or the system's keychain.
//!
//! Every conversation has a folder of its own under `~/.antimatter/gemini`, with the files of both sides.

mod api;
mod files;
mod key;
mod program;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use antimatter_core::error::{Error, Result, refused};
use antimatter_core::paths::Paths;
use antimatter_core::shield::holds_secret;
use antimatter_core::store::Store;
use serde_json::{Value, json};

use files::Folder;
pub use key::KeyFrom;

/// Longer messages belong in a file.
const LONGEST_MESSAGE: usize = 200_000;
/// Where people get a key, and where Google explains how to install its program.
pub const KEY_PAGE: &str = "https://aistudio.google.com/apikey";
pub const PROGRAM_PAGE: &str = "https://antigravity.google/docs/cli";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Google,
    Key,
}

impl Way {
    pub fn id(self) -> &'static str {
        match self {
            Way::Google => "google",
            Way::Key => "key",
        }
    }

    pub fn from_id(id: &str) -> Option<Way> {
        [Way::Google, Way::Key].into_iter().find(|way| way.id() == id)
    }

    /// The two ways name their models differently, so each has a choice of its own.
    fn model_setting(self) -> &'static str {
        match self {
            Way::Google => "gemini_model_google",
            Way::Key => "gemini_model_key",
        }
    }
}

#[derive(Debug)]
pub struct State {
    /// Google's program is installed.
    pub program: bool,
    pub signed_in: bool,
    pub key: Option<KeyFrom>,
    /// What the user chose; without a choice the first way that works is used.
    pub chosen: Option<Way>,
    /// The way the next message would go.
    pub way: Option<Way>,
    /// The model chosen for that way; without one, its default.
    pub model: Option<String>,
}

#[derive(Debug, Default)]
pub struct Message<'a> {
    pub text: &'a str,
    pub files: &'a [PathBuf],
    /// Files outside the project that the user agreed to send, as `outside` listed them.
    pub agreed: &'a [PathBuf],
    /// The conversation to go on with; a new one without it.
    pub chat: Option<&'a str>,
    pub model: Option<&'a str>,
    /// Ask for a picture. Only the key way has models for this.
    pub image: bool,
}

#[derive(Debug)]
pub struct Answer {
    pub text: String,
    pub chat: String,
    /// What Gemini gave back, as files on this computer.
    pub files: Vec<PathBuf>,
    pub way: Way,
}

#[derive(Debug)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub ts: i64,
    pub turns: u64,
    pub way: Option<Way>,
}

pub fn state(store: &Store) -> Result<State> {
    let program = program::find();
    let signed_in = program.as_deref().is_some_and(program::signed_in);
    let key = key::source();
    let chosen = store.setting("gemini_way")?.as_deref().and_then(Way::from_id);
    let way = chosen.or(if signed_in {
        Some(Way::Google)
    } else if key.is_some() {
        Some(Way::Key)
    } else {
        None
    });
    let model = way.map(|w| store.setting(w.model_setting())).transpose()?.flatten();
    Ok(State { program: program.is_some(), signed_in, key, chosen, way, model })
}

/// `None` goes back to the first way that works.
pub fn choose_way(store: &Store, way: Option<Way>) -> Result<()> {
    store.set_setting("gemini_way", way.map(Way::id))
}

/// `None` goes back to the default model of that way.
pub fn choose_model(store: &Store, way: Way, model: Option<&str>) -> Result<()> {
    store.set_setting(way.model_setting(), model.map(model_name).transpose()?)
}

/// The models the user's own access offers.
pub fn models(way: Way) -> Result<Vec<String>> {
    match way {
        Way::Google => program::models(&installed()?),
        Way::Key => api::models(api::HOST, &key::read()?),
    }
}

/// Opens Google's own sign-in, which happens in the user's browser. It is done when `state` says so.
pub fn sign_in() -> Result<()> {
    program::sign_in(&installed()?)
}

pub fn sign_out() -> Result<()> {
    program::sign_out(&installed()?)
}

/// Keeps the key in the system's keychain; `None` takes it out.
pub fn keep_key(key: Option<&str>) -> Result<()> {
    key::keep(key)
}

pub fn send(paths: &Paths, store: &Store, message: &Message<'_>) -> Result<Answer> {
    let state = state(store)?;
    let way = if message.image && state.key.is_some() { Way::Key } else { state.way.ok_or_else(no_access)? };
    let access = match way {
        Way::Google if message.image => {
            return Err(refused(
                "gemini_key",
                "Pictures need a Gemini API key; the Google sign-in does not offer them.",
            ));
        }
        Way::Google => {
            let program = installed()?;
            if !state.signed_in {
                return Err(no_access());
            }
            Access::Google(program)
        }
        Way::Key => Access::Key { host: api::HOST.to_owned(), key: key::read()? },
    };
    let chosen = match message.model {
        Some(model) => Some(model.to_owned()),
        None if message.image => None,
        None => store.setting(way.model_setting())?,
    };
    exchange(paths, &access, chosen.as_deref(), message)
}

enum Access {
    Google(PathBuf),
    Key { host: String, key: String },
}

/// One message and its answer. Nothing of a failed attempt stays behind.
fn exchange(paths: &Paths, access: &Access, model: Option<&str>, message: &Message<'_>) -> Result<Answer> {
    let way = match access {
        Access::Google(_) => Way::Google,
        Access::Key { .. } => Way::Key,
    };
    let model = model.map(model_name).transpose()?;
    let text = message.text.trim();
    if text.is_empty() {
        return Err(refused("gemini", "The message is empty."));
    }
    if text.chars().count() > LONGEST_MESSAGE {
        return Err(refused(
            "gemini",
            format!("The message is longer than {LONGEST_MESSAGE} characters. Send it as a file."),
        ));
    }
    if holds_secret(text) {
        return Err(refused(
            "gemini_secret",
            "The message holds what looks like a password or key, so it was not sent.",
        ));
    }
    let outgoing = files::check(paths, message.files, message.agreed)?;

    let (id, fresh) = match message.chat {
        Some(id) => (id.to_owned(), false),
        None => (uuid::Uuid::new_v4().to_string(), true),
    };
    let home = chat_folder(paths, &id)?;
    let mut log = if fresh { json!({"title": title(text), "turns": 0}) } else { read_log(&home)? };
    match log["way"].as_str() {
        Some(before) if before != way.id() => {
            return Err(refused(
                "gemini_way",
                "This conversation was held the other way (Google sign-in or API key). Start a new one, or switch back.",
            ));
        }
        _ => log["way"] = way.id().into(),
    }

    let folder = Folder::open(&home.join("files"))?;
    let sent = match folder.take_in(&outgoing) {
        Ok(sent) => sent,
        Err(why) => {
            if fresh {
                fs::remove_dir_all(&home)?;
            }
            return Err(why);
        }
    };
    let result = match access {
        Access::Google(program) => program::ask(program, &folder, &mut log, model, text, &sent),
        Access::Key { host, key } => api::ask(host, key, &folder, &mut log, model, message.image, text, &sent),
    }
    .and_then(|(text, files)| {
        log["turns"] = (log["turns"].as_u64().unwrap_or(0) + 1).into();
        log["ts"] = now().into();
        write_log(&home, &log)?;
        Ok(Answer { text, chat: id, files, way })
    });
    if result.is_err() {
        // The first failure is the one to report, whether or not the clearing works.
        let _ = if fresh { fs::remove_dir_all(&home) } else { folder.drop_files(&sent) };
    }
    result
}

/// The files that need the user's word before they are sent: real place and size.
pub fn outside(paths: &Paths, files: &[PathBuf]) -> Result<Vec<(PathBuf, usize)>> {
    files::outside(paths, files)
}

/// The conversations with Gemini, newest first.
pub fn chats(paths: &Paths) -> Result<Vec<Chat>> {
    let entries = match fs::read_dir(home(paths)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut chats: Vec<Chat> = entries
        .filter_map(|entry| {
            let id = entry.ok()?.file_name().into_string().ok()?;
            let log = read_log(&chat_folder(paths, &id).ok()?).ok()?;
            Some(Chat {
                title: log["title"].as_str().unwrap_or_default().to_owned(),
                ts: log["ts"].as_i64().unwrap_or(0),
                turns: log["turns"].as_u64().unwrap_or(0),
                way: log["way"].as_str().and_then(Way::from_id),
                id,
            })
        })
        .collect();
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.ts));
    Ok(chats)
}

/// Deletes a conversation with every file in it, for good. What Google keeps on its side is not touched.
pub fn delete_chat(paths: &Paths, id: &str) -> Result<()> {
    let folder = chat_folder(paths, id)?;
    if !folder.is_dir() {
        return Err(no_chat());
    }
    Ok(fs::remove_dir_all(folder)?)
}

fn home(paths: &Paths) -> PathBuf {
    paths.home.join("gemini")
}

/// The id becomes part of a path, so it must be one that was handed out here.
fn chat_folder(paths: &Paths, id: &str) -> Result<PathBuf> {
    match uuid::Uuid::try_parse(id) {
        Ok(known) if known.to_string() == id => Ok(home(paths).join(id)),
        _ => Err(no_chat()),
    }
}

fn read_log(folder: &Path) -> Result<Value> {
    match fs::read_to_string(folder.join("chat.json")) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(log @ Value::Object(_)) => Ok(log),
            _ => Err(refused("gemini_chat", "The record of this conversation is damaged. Start a new one.")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(no_chat()),
        Err(e) => Err(e.into()),
    }
}

fn write_log(folder: &Path, log: &Value) -> Result<()> {
    let draft = folder.join("chat.json.new");
    fs::write(&draft, serde_json::to_vec(log)?)?;
    Ok(fs::rename(draft, folder.join("chat.json"))?)
}

fn title(text: &str) -> String {
    text.lines().next().unwrap_or_default().chars().take(80).collect()
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// A model's name goes into an address and a command line.
fn model_name(name: &str) -> Result<&str> {
    let fits = name.len() <= 80
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'));
    if fits { Ok(name) } else { Err(refused("gemini", format!("\"{name}\" is not the name of a model."))) }
}

fn installed() -> Result<PathBuf> {
    program::find().ok_or_else(|| {
        refused(
            "gemini_program",
            format!("Google's Antigravity program (agy) is not installed. Google explains how: {PROGRAM_PAGE}"),
        )
    })
}

fn no_access() -> Error {
    refused(
        "gemini_access",
        "Gemini is not set up yet. Sign in with Google, or add a Gemini API key, in the Antimatter app under Settings.",
    )
}

fn no_chat() -> Error {
    refused("no_gemini_chat", "There is no conversation with Gemini under this id.")
}
