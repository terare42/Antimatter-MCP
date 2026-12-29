// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeps the archive up to date in the background.

use std::fs::{File, OpenOptions};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use crate::error::Result;
use crate::paths::Paths;
use crate::store::Store;

const POLL: Duration = Duration::from_secs(15);
const PATIENCE: Duration = Duration::from_secs(30);
/// The catalog is read again every so many rounds.
const CATALOG_EVERY: u32 = 20;

/// Runs until the process ends. Any number of processes may run this; one of them imports and
/// another takes over when it is gone. Errors are reported and tried again in the next round.
pub fn keep(paths: &Paths) -> ! {
    let mut store: Option<Store> = None;
    let mut lead: Option<File> = None;
    let mut round = 0;
    loop {
        let problem = match catch_unwind(AssertUnwindSafe(|| turn(paths, &mut store, &mut lead, round))) {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e.to_string()),
            Err(_) => Some("a bug".to_owned()),
        };
        if let Some(problem) = problem {
            eprintln!("antimatter: background work failed: {problem}");
            store = None; // opened afresh next time
        }
        round = (round + 1) % CATALOG_EVERY;
        std::thread::sleep(POLL);
    }
}

fn turn(paths: &Paths, store: &mut Option<Store>, lead: &mut Option<File>, round: u32) -> Result<()> {
    let store = match store {
        Some(open) => open,
        None => store.insert(Store::open(paths.clone(), PATIENCE)?),
    };
    if round == 0 {
        store.sync_catalog()?; // every project has its own, so this is not left to one process
    }
    if lead.is_none() {
        let lock = OpenOptions::new().create(true).truncate(false).write(true).open(paths.home.join("sync.lock"))?;
        if lock.try_lock().is_ok() {
            *lead = Some(lock);
        }
    }
    if lead.is_some() {
        store.sync(None)?;
        while store.tidy(Duration::from_secs(2))? {}
        store.finish_wipe()?;
        store.list_words(Duration::from_secs(2))?; // goes on in the next round, so that new messages do not wait
        if round == 0 {
            store.trim_served()?;
            store.trim_failures()?;
            store.watch_habits()?;
        }
        store.read_usage(Duration::from_secs(3))?;
    }
    Ok(())
}
