// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The archive behind Antimatter: import, search, brains. No network, no protocol.

pub mod error;
pub mod paths;
mod synonyms;
pub mod text;

pub mod apps;
pub mod backups;
pub mod brain;
pub mod catalog;
pub mod craft;
pub mod guard;
pub mod habits;
pub mod import_chats;
pub mod ingest;
pub mod keeper;
mod known;
pub mod ledger;
pub mod legacy;
pub mod map;
mod memo;
pub mod open_ends;
pub mod private;
pub mod purge;
pub mod scan;
pub mod search;
pub mod servers;
mod settings_file;
pub mod setup;
pub mod shelf;
pub mod shield;
mod spelling;
pub mod stale;
pub mod store;
pub mod summary;
pub mod timeline;
pub mod trash;
pub mod usage;
pub mod view;

#[cfg(test)]
mod tests;
