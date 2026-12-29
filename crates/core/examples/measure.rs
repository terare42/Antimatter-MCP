// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Times the operations people wait for, on an archive that exists already.
//!
//! `cargo run --release --example measure -- <antimatter folder> <project folder> <rare words> <common words>`
//! With only one group of words, that single search is timed; with none, the upkeep.

use std::time::{Duration, Instant};

use antimatter_core::error::Result;
use antimatter_core::paths::Paths;
use antimatter_core::search::Query;
use antimatter_core::store::Store;

fn time<T>(name: &str, mut run: impl FnMut() -> Result<T>) {
    let mut taken = [0.0; 2];
    for slot in &mut taken {
        let start = Instant::now();
        let failed = run().err();
        *slot = start.elapsed().as_secs_f64() * 1000.0;
        if let Some(e) = failed {
            println!("{name}: {e}");
        }
    }
    println!("{name:24}{:9.1} ms{:9.1} ms", taken[0], taken[1]);
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // One search and nothing before it, for the first search after a restart.
    if let [home, project, words] = &args[..] {
        let paths = Paths { home: home.into(), project: project.into(), ..Paths::from_env() };
        let store = Store::open(paths, Duration::from_secs(30))?;
        for everywhere in [true, false] {
            let start = Instant::now();
            let found = store.search(&Query { text: words.clone(), everywhere, limit: 10, ..Query::default() })?;
            let ids: Vec<i64> = found.hits.iter().map(|h| h.id).collect();
            println!("{:.0} ms {ids:?} {:?}", start.elapsed().as_secs_f64() * 1000.0, found.spellings);
        }
        return Ok(());
    }
    // The upkeep that is otherwise done in the background.
    if let [home, project] = &args[..] {
        let paths = Paths { home: home.into(), project: project.into(), ..Paths::from_env() };
        let start = Instant::now();
        let store = Store::open(paths, Duration::from_secs(30))?;
        println!("open {:.1} s", start.elapsed().as_secs_f64());
        while store.tidy(Duration::from_secs(2))? {}
        while store.list_words(Duration::from_secs(2))? {}
        println!("upkeep {:.1} s", start.elapsed().as_secs_f64());
        return Ok(());
    }
    let [home, project, rare, common] = &args[..] else {
        eprintln!("usage: measure <antimatter folder> <project folder> <rare words> <common words>");
        std::process::exit(2);
    };
    let paths = Paths { home: home.into(), project: project.into(), ..Paths::from_env() };
    let open = || Store::open(paths.clone(), Duration::from_secs(30));
    time("open", open);
    let store = open()?;
    let key = store.project().to_owned();
    let one = common.split(' ').next().unwrap_or(common);
    let find = |text: &str, everywhere: bool| {
        store.search(&Query { text: text.to_owned(), everywhere, limit: 10, ..Query::default() })
    };
    time("search rare", || find(rare, false));
    time("search common", || find(common, false));
    time("search every project", || find(common, true));
    time("search one word", || find(one, false));
    time("search one, everywhere", || find(one, true));
    time("search nothing", || find(&format!("zxqwv {common}"), false));
    // Letters two and three swapped: a mistake in a word that is there.
    let mut letters: Vec<char> = rare.split(' ').next().unwrap_or(rare).chars().collect();
    if letters.len() > 3 {
        letters.swap(1, 2);
    }
    let wrong: String = letters.into_iter().collect();
    time("search misspelled", || find(&wrong, true));
    for s in find(&wrong, true)?.spellings {
        println!("  {} -> {}", s.typed, s.meant);
    }
    let long =
        format!("how did we install {rare} with {common} back then, and which version was it, because {rare} failed");
    time("recall short", || {
        store.clear_recalled("measure")?;
        store.recall("measure", &key, rare)
    });
    time("recall long", || {
        store.clear_recalled("measure")?;
        store.recall("measure", &key, &long)
    });
    let chats = store.chats(None, 200)?;
    time("chat list", || store.chats(None, 200));
    time("chat list, one project", || store.chats(Some(&key), 15));
    if let Some(chat) = chats.iter().max_by_key(|c| c.count) {
        println!("largest chat: {} messages", chat.count);
        time("brain of largest chat", || store.chat_brain(&chat.id));
        time("messages of it", || store.messages(&chat.id, i64::MAX, true, 60, None));
        time("message with neighbours", || store.around(chat.last_id, 3, 3, 3000));
    }
    time("overview", || store.overview());
    time("notes", || store.notes(None, 100));
    time("files waiting", || store.pending_files());
    Ok(())
}
