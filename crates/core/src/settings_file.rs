// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Settings files that belong to other programs: read once, changed carefully, never left half written.

use std::fmt::Display;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result, refused};

/// Settings can hold keys: a new file is readable for its owner only, from the first moment on.
fn create_private(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// Writes a file so that a crash leaves either the old or the new one, never half of it.
/// `check` runs right before the new one takes its place and can still stop it.
pub(crate) fn replace(path: &Path, bytes: &[u8], check: impl FnOnce() -> Result<()>) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // A link is followed, so that settings kept in a dotfiles folder stay there.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut name = path.clone().into_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let fresh = PathBuf::from(name);
    let written = create_private(&fresh)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| match fs::metadata(&path) {
            Ok(old) => fs::set_permissions(&fresh, old.permissions()),
            Err(_) => Ok(()),
        })
        .map_err(Into::into)
        .and_then(|()| check())
        .and_then(|()| Ok(fs::rename(&fresh, &path)?));
    if written.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    written
}

fn mentions_program(settings: &[u8]) -> bool {
    [&b"bin/antimatter"[..], br"bin\\antimatter", br"bin\antimatter"]
        .iter()
        .any(|p| memchr::memmem::find(settings, p).is_some())
}

pub(crate) struct SettingsFile {
    path: PathBuf,
    /// As it was read; `None` when there was no file.
    before: Option<Vec<u8>>,
}

impl SettingsFile {
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let before = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(SettingsFile { path: path.to_owned(), before })
    }

    /// The content without a byte order mark; empty when there is no file.
    pub(crate) fn text(&self) -> Result<&str> {
        let bytes = self.before.as_deref().unwrap_or_default();
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        std::str::from_utf8(bytes).map_err(|e| self.damaged("text", &e))
    }

    pub(crate) fn is_new(&self) -> bool {
        self.before.is_none()
    }

    pub(crate) fn damaged(&self, format: &str, why: &dyn Display) -> Error {
        let file = self.path.display();
        refused("damaged_settings", format!("{file} is not valid {format} ({why}). Nothing was changed."))
    }

    pub(crate) fn odd(&self, key: &str) -> Error {
        refused("odd_settings", format!("\"{key}\" in {} is not an object.", self.path.display()))
    }

    /// From now on only its owner may read the file. Windows keeps the user's folder private by itself.
    pub(crate) fn make_private(&self) -> Result<()> {
        #[cfg(unix)]
        if !self.is_new() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// Saves the file, keeping a copy of what it was. Refuses when somebody else changed it meanwhile.
    pub(crate) fn save(&self, text: &str) -> Result<()> {
        self.save_with(text, true)
    }

    /// `copy` is false when the file may hold keys that must not live on in the copy.
    pub(crate) fn save_with(&self, text: &str, copy: bool) -> Result<()> {
        if self.before.as_deref() == Some(text.as_bytes()) {
            return Ok(());
        }
        self.unchanged()?;
        if let Some(before) = self.before.as_ref().filter(|_| copy) {
            let mut name = self.path.clone().into_os_string();
            name.push(".antimatter-backup");
            let backup = Path::new(&name);
            // The copy worth keeping is the one from before Antimatter, not from its second installation.
            if !backup.exists() || !mentions_program(before) {
                replace(backup, before, || Ok(()))?;
            }
        }
        replace(&self.path, text.as_bytes(), || self.unchanged())
    }

    /// Deletes the file, unless somebody else changed it meanwhile.
    pub(crate) fn remove(&self) -> Result<()> {
        self.unchanged()?;
        Ok(fs::remove_file(&self.path)?)
    }

    fn unchanged(&self) -> Result<()> {
        if fs::read(&self.path).ok() == self.before {
            return Ok(());
        }
        Err(refused(
            "settings_changed",
            format!("{} changed while Antimatter was working on it. Run the command again.", self.path.display()),
        ))
    }
}
