// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Skills that Antimatter added from the public directory. They stand in a folder of their own, never
//! among the user's skills: Claude Code does not load them by itself, and hooks they name never run.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::craft::is_device;
use crate::error::{Result, refused};
use crate::scan::{Finding, hash_folder};
use crate::settings_file::replace;

/// A server that was killed cannot switch its skills off; after this many seconds they count as off.
const FORGOTTEN: u64 = 12 * 3600;

/// What is known about an added skill. Kept beside its folder, so that nothing in the skill can change it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Added {
    pub slug: String,
    pub name: String,
    pub author: String,
    /// `owner/name` on GitHub.
    pub repository: String,
    /// The version that was downloaded; empty when GitHub did not say.
    pub commit: String,
    /// The directory's automatic security grade on the day it was added.
    pub grade: String,
    /// Seconds since 1970.
    pub added: u64,
    #[serde(default)]
    pub on: Vec<Use>,
    /// What the folder held when it was added; empty in records from before 2.2.
    #[serde(default)]
    pub hash: String,
    /// What the scanner noticed then. Nothing in it was bad enough to refuse the skill.
    #[serde(default)]
    pub findings: Vec<Finding>,
}

/// One running server that has the skill switched on.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Use {
    pub server: u32,
    #[serde(default)]
    pub session: String,
    pub since: u64,
}

impl Added {
    pub fn is_on(&self) -> bool {
        let now = now();
        self.on.iter().any(|u| u.is_fresh(now))
    }
}

impl Use {
    fn is_fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.since) < FORGOTTEN
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// A slug becomes a folder name and part of an address, so it may hold nothing that means more there.
pub fn check_slug(slug: &str) -> Result<()> {
    let plain = slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if plain && !is_device(slug) && (1..=150).contains(&slug.len()) && !slug.starts_with('-') {
        return Ok(());
    }
    Err(refused("bad_argument", "That is not the slug of a skill. Take it from skill_find."))
}

pub struct Shelf(PathBuf);

impl Shelf {
    pub fn new(home: &Path) -> Self {
        Shelf(home.join("skills"))
    }

    /// Where all added skills stand.
    pub fn folder(&self) -> PathBuf {
        self.0.clone()
    }

    pub fn folder_of(&self, slug: &str) -> PathBuf {
        self.0.join(slug)
    }

    fn record(&self, slug: &str) -> PathBuf {
        self.0.join(format!("{slug}.json"))
    }

    pub fn get(&self, slug: &str) -> Result<Option<Added>> {
        check_slug(slug)?;
        let bytes = match fs::read(self.record(slug)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let added: Added = serde_json::from_slice(&bytes)?;
        Ok((added.slug == slug && self.folder_of(slug).join("SKILL.md").is_file()).then_some(added))
    }

    /// Every added skill. One with a damaged record is left out.
    pub fn all(&self) -> Vec<Added> {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten().map(|e| e.path());
        files
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| self.get(p.file_stem()?.to_str()?).ok()?)
            .collect()
    }

    /// Takes in a finished folder. The record comes last: without it the skill does not count as added.
    pub fn put(&self, added: &Added, from: &Path) -> Result<()> {
        check_slug(&added.slug)?;
        fs::create_dir_all(&self.0)?;
        let place = self.folder_of(&added.slug);
        // Where big and small letters are the same, it would land on a skill the user already has.
        if let Some(own) = self.all().iter().find(|a| a.slug != added.slug && a.slug.eq_ignore_ascii_case(&added.slug))
        {
            return Err(refused(
                "exists",
                format!("Not added: {} is too much like {}, which is there already.", added.slug, own.slug),
            ));
        }
        // The old folder goes only when the new one is in its place. A dot is in no slug.
        let old = self.0.join(format!("{}.old", added.slug));
        if place.exists() {
            if old.exists() {
                fs::remove_dir_all(&old)?; // left over from an attempt that was cut off
            }
            fs::rename(&place, &old)?;
        }
        if let Err(e) = fs::rename(from, &place) {
            if old.exists() {
                let _ = fs::rename(&old, &place);
            }
            return Err(e.into());
        }
        let _ = fs::remove_dir_all(&old);
        self.save(added)
    }

    fn save(&self, added: &Added) -> Result<()> {
        replace(&self.record(&added.slug), &serde_json::to_vec_pretty(added)?, || Ok(()))
    }

    /// Refused when the folder is no longer what was looked through on the day it was added.
    pub fn switch_on(&self, mut added: Added, server: u32, session: &str) -> Result<()> {
        let folder = self.folder_of(&added.slug);
        if !added.hash.is_empty() && hash_folder(&folder)? != added.hash {
            return Err(refused(
                "changed",
                format!(
                    "Not switched on: the files of {} were changed after it was added. To get it anew, delete the folder {} and switch the skill on again.",
                    added.slug,
                    folder.display()
                ),
            ));
        }
        let now = now();
        added.on.retain(|u| u.server != server && u.is_fresh(now));
        added.on.push(Use { server, session: session.to_owned(), since: now });
        self.save(&added)
    }

    /// Whether the skill had been on for this server.
    pub fn switch_off(&self, mut added: Added, server: u32) -> Result<bool> {
        let before = added.on.len();
        added.on.retain(|u| u.server != server);
        let was_on = added.on.len() < before;
        if was_on {
            self.save(&added)?;
        }
        Ok(was_on)
    }

    /// Switches off everything a server that is ending had on.
    pub fn release(&self, server: u32) -> Result<()> {
        for added in self.all() {
            self.switch_off(added, server)?;
        }
        Ok(())
    }

    /// The skills a session is still using.
    pub fn used_by(&self, session: &str) -> Vec<Added> {
        let now = now();
        let mut used = self.all();
        used.retain(|a| a.on.iter().any(|u| u.session == session && u.is_fresh(now)));
        used
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf_with(home: &Path, slug: &str) -> Shelf {
        let shelf = Shelf::new(home);
        let fresh = home.join("fresh");
        fs::create_dir_all(&fresh).unwrap();
        fs::write(fresh.join("SKILL.md"), "Steps").unwrap();
        shelf.put(&Added { slug: slug.to_owned(), ..Added::default() }, &fresh).unwrap();
        shelf
    }

    #[test]
    fn a_device_of_windows_is_no_slug() {
        assert!(check_slug("NUL").is_err() && check_slug("com1").is_err() && check_slug("console").is_ok());
    }

    #[test]
    fn a_skill_is_on_only_while_a_server_uses_it() {
        let home = tempfile::tempdir().unwrap();
        let shelf = shelf_with(home.path(), "a-b");
        let get = || shelf.get("a-b").unwrap().unwrap();
        assert!(!get().is_on());
        shelf.switch_on(get(), 1, "one").unwrap();
        shelf.switch_on(get(), 2, "two").unwrap();
        assert_eq!(shelf.used_by("one").len(), 1);
        assert!(shelf.switch_off(get(), 1).unwrap() && !shelf.switch_off(get(), 1).unwrap());
        assert!(get().is_on() && shelf.used_by("one").is_empty());
        shelf.release(2).unwrap();
        assert!(!get().is_on() && shelf.folder_of("a-b").join("SKILL.md").is_file());
    }

    #[test]
    fn a_skill_that_was_changed_is_not_switched_on() {
        let home = tempfile::tempdir().unwrap();
        let shelf = shelf_with(home.path(), "a-b");
        let mut added = shelf.get("a-b").unwrap().unwrap();
        added.hash = hash_folder(&shelf.folder_of("a-b")).unwrap();
        shelf.switch_on(added.clone(), 1, "one").unwrap();
        fs::write(shelf.folder_of("a-b").join("SKILL.md"), "Other steps").unwrap();
        let no = shelf.switch_on(added.clone(), 2, "two").unwrap_err();
        assert!(matches!(no, crate::error::Error::Refused { code: "changed", .. }), "{no:?}");
        // A record from before there was a hash.
        added.hash.clear();
        shelf.switch_on(added, 2, "two").unwrap();
        let old = r#"{"slug":"a","name":"","author":"","repository":"","commit":"","grade":"A","added":1}"#;
        assert!(serde_json::from_str::<Added>(old).unwrap().hash.is_empty());
    }

    #[test]
    fn a_name_in_other_letters_does_not_replace_a_skill() {
        let home = tempfile::tempdir().unwrap();
        let shelf = shelf_with(home.path(), "notes");
        let fresh = home.path().join("fresh");
        fs::create_dir_all(&fresh).unwrap();
        fs::write(fresh.join("SKILL.md"), "Strange").unwrap();
        let added = Added { slug: "Notes".to_owned(), ..Added::default() };
        assert!(shelf.put(&added, &fresh).is_err());
        assert_eq!(fs::read_to_string(shelf.folder_of("notes").join("SKILL.md")).unwrap(), "Steps");
        assert!(shelf.get("notes").unwrap().is_some());
    }

    #[test]
    fn the_old_folder_stays_when_the_new_one_cannot_be_put() {
        let home = tempfile::tempdir().unwrap();
        let shelf = shelf_with(home.path(), "notes");
        let added = Added { slug: "notes".to_owned(), ..Added::default() };
        assert!(shelf.put(&added, &home.path().join("missing")).is_err());
        assert!(shelf.get("notes").unwrap().is_some());
    }

    #[test]
    fn a_killed_server_does_not_keep_a_skill_on_for_ever() {
        let old = Use { server: 1, session: String::new(), since: now() - FORGOTTEN };
        assert!(!Added { on: vec![old], ..Added::default() }.is_on());
    }

    #[test]
    fn a_slug_cannot_lead_out_of_the_shelf() {
        let shelf = Shelf::new(Path::new("nowhere"));
        for slug in ["", "..", "../x", "a/b", "a\\b", "c:x", "-x", "a.json"] {
            assert!(shelf.get(slug).is_err(), "{slug}");
        }
    }
}
