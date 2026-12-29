// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The user's own key for the Gemini API. It is never written to the archive, a log or an address.

use antimatter_core::error::{Error, Result, refused};
use keyring::Entry;

const VARIABLES: [&str; 2] = ["GEMINI_API_KEY", "GOOGLE_API_KEY"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFrom {
    Keychain,
    Environment,
}

impl KeyFrom {
    pub fn id(self) -> &'static str {
        match self {
            KeyFrom::Keychain => "keychain",
            KeyFrom::Environment => "environment",
        }
    }
}

pub fn source() -> Option<KeyFrom> {
    lookup().map(|(_, from)| from)
}

pub fn read() -> Result<String> {
    lookup().map(|(key, _)| key).ok_or_else(super::no_access)
}

pub fn keep(key: Option<&str>) -> Result<()> {
    let entry = entry().map_err(closed)?;
    let Some(key) = key.map(str::trim) else {
        return match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(why) => Err(closed(why)),
        };
    };
    // A header cannot carry anything else, and a pasted sentence is a mistake better noticed here.
    if key.len() < 20 || key.len() > 400 || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(refused("bad_key", "This does not look like a Gemini API key."));
    }
    entry.set_password(key).map_err(closed)
}

/// What the user typed into the app comes before what the environment happens to hold.
fn lookup() -> Option<(String, KeyFrom)> {
    if let Some(key) = entry().ok().and_then(|e| e.get_password().ok()) {
        return Some((key, KeyFrom::Keychain));
    }
    VARIABLES
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|key| key.trim().to_owned())
        .find(|key| !key.is_empty())
        .map(|key| (key, KeyFrom::Environment))
}

fn entry() -> keyring::Result<Entry> {
    Entry::new("Antimatter", "gemini-api-key")
}

fn closed(why: keyring::Error) -> Error {
    refused("keychain", format!("The system's keychain did not work ({why})."))
}
