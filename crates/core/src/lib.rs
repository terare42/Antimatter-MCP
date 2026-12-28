//! The archive behind Antimatter: import, search, brains. No network, no protocol.

pub mod error;
pub mod paths;
pub mod text;

pub mod apps;
pub mod backups;
pub mod brain;
pub mod catalog;
pub mod ingest;
pub mod keeper;
mod known;
pub mod ledger;
pub mod legacy;
pub mod map;
mod memo;
pub mod purge;
pub mod search;
pub mod servers;
mod settings_file;
pub mod setup;
pub mod shelf;
pub mod shield;
mod spelling;
pub mod store;
pub mod timeline;
pub mod trash;
pub mod usage;
pub mod view;

#[cfg(test)]
mod tests;
