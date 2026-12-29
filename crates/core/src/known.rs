// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Claude reads in every session anyway: rule files and its own memory.
//! Repeating it costs tokens, and a second copy goes stale and contradicts the first.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::store::Store;
use crate::text::fold;

/// More than this of one file is not read; rule files are far smaller.
const MOST: u64 = 200_000;

/// Runs of three words, the measure of how much two texts say the same.
#[derive(Default)]
pub(crate) struct Runs(HashSet<String>);

impl Runs {
    pub fn of(text: &str) -> Self {
        let low = fold(text);
        let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        Runs(words.windows(3).map(|w| w.join(" ")).collect())
    }

    /// The share of `self` that stands in `other`, from 0 to 1.
    pub fn within(&self, other: &Runs) -> f64 {
        if self.0.is_empty() {
            return 0.0;
        }
        self.0.iter().filter(|run| other.0.contains(*run)).count() as f64 / self.0.len() as f64
    }
}

fn runs_in(path: &Path) -> Option<Runs> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(MOST).read_to_end(&mut bytes).ok()?;
    Some(Runs::of(&String::from_utf8_lossy(&bytes)))
}

impl Store {
    /// The files whose text Claude has in front of it in this project.
    pub(crate) fn known(&self) -> Vec<(PathBuf, Runs)> {
        let paths = &self.paths;
        let mut files = vec![
            paths.claude.join("CLAUDE.md"),
            paths.home.join("rules.md"),
            paths.project.join("CLAUDE.md"),
            paths.project.join("CLAUDE.local.md"),
        ];
        let folder: String =
            paths.project.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let memory = paths.transcripts().join(folder).join("memory");
        files.extend(
            std::fs::read_dir(memory)
                .into_iter()
                .flatten()
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "md"))
                .take(100),
        );
        files.into_iter().filter_map(|file| Some((file.clone(), runs_in(&file)?))).collect()
    }

    /// The file that already says most of `text`, if there is one.
    pub fn stands_in(&self, text: &str) -> Option<PathBuf> {
        let own = Runs::of(text);
        self.known().into_iter().find(|(_, file)| own.within(file) >= 0.6).map(|(path, _)| path)
    }
}
