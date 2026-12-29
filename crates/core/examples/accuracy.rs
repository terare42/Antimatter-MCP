// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Counts how many questions with a known answer find the right record.
//!
//! `cargo run --release --example accuracy -- <antimatter folder> <project folder> <questions file>`
//! One question per line: the words searched for, a tab, and a piece of text only the right record holds.
//! Keep the file out of the repository: it is made of private conversations.

use std::time::Duration;

use antimatter_core::error::Result;
use antimatter_core::paths::Paths;
use antimatter_core::search::Query;
use antimatter_core::store::Store;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, project, file] = &args[..] else {
        eprintln!("usage: accuracy <antimatter folder> <project folder> <questions file>");
        std::process::exit(2);
    };
    let questions = std::fs::read_to_string(file).expect("the questions file can be read");
    let paths = Paths { home: home.into(), project: project.into(), ..Paths::from_env() };
    let store = Store::open(paths, Duration::from_secs(30))?;
    let (mut asked, mut first, mut five) = (0, 0, 0);
    for (words, answer) in questions.lines().filter_map(|l| l.split_once('\t')) {
        let query = Query { text: words.to_owned(), everywhere: true, limit: 5, ..Query::default() };
        let hits = store.search(&query)?.hits;
        let answer = answer.trim().to_lowercase();
        let place = hits.iter().position(|h| h.text.to_lowercase().contains(&answer));
        asked += 1;
        first += usize::from(place == Some(0));
        five += usize::from(place.is_some());
        println!("{:>4}  {words}", place.map_or("-".to_owned(), |p| (p + 1).to_string()));
    }
    println!("{asked} questions: {first} right in first place, {five} among the first five");
    Ok(())
}
