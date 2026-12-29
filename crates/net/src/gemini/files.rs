// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The files that go to Gemini and come back.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use antimatter_core::error::{Result, refused};
use antimatter_core::map::on_this_computer;
use antimatter_core::paths::Paths;
use antimatter_core::shield::holds_secret;
use antimatter_core::text::unseen;

use crate::is_device;

/// The API takes 100 MB per request, and files grow by a third on the way.
pub const MOST_BYTES: u64 = 70 << 20;
const BIGGEST_FILE: u64 = 50 << 20;
const MOST_FILES: usize = 20;
/// A program that fills its folder does not fill the answer.
const MOST_RECEIVED: usize = 100;
const DEEPEST: usize = 6;

/// A file that may go out, as it was when it was looked at: what is sent is what was checked.
struct Checked {
    path: PathBuf,
    bytes: Vec<u8>,
    outside: bool,
}

/// Looks at every file before anything is copied and gives back names and contents. A file from outside the
/// project needs the user's word: `agreed` holds the ones they said yes to, as `outside` listed them.
pub fn check(paths: &Paths, files: &[PathBuf], agreed: &[PathBuf]) -> Result<Vec<(String, Vec<u8>)>> {
    let checked = look_at(paths, files)?;
    if let Some(file) = checked.iter().find(|file| file.outside && !agreed.contains(&file.path)) {
        return Err(refused(
            "gemini_outside",
            format!("{} is outside this project, so the user has to agree before it is sent.", file.path.display()),
        ));
    }
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok(checked.into_iter().map(|file| (name(&file.path), file.bytes)).collect())
}

/// The files that lie outside the project, with their real places and sizes.
pub fn outside(paths: &Paths, files: &[PathBuf]) -> Result<Vec<(PathBuf, usize)>> {
    let checked = look_at(paths, files)?;
    Ok(checked.into_iter().filter(|file| file.outside).map(|file| (file.path, file.bytes.len())).collect())
}

/// Every file must exist, fit, be of a kind that can be looked into, and not hold credentials.
fn look_at(paths: &Paths, files: &[PathBuf]) -> Result<Vec<Checked>> {
    if files.len() > MOST_FILES {
        return Err(refused("gemini_file", format!("At most {MOST_FILES} files go with one message.")));
    }
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let own = real(&paths.home);
    let talks = own.join("gemini");
    let project = real(&paths.project);
    // Started in the user's home folder or above it, the "project" would be everything they have.
    let whole_home = std::env::home_dir().is_some_and(|home| real(&home).starts_with(&project));
    let apps = [&paths.claude, &paths.claude_json, &paths.apps.codex, &paths.apps.gemini, &paths.apps.opencode];
    let apps = apps.map(|path| real(path));
    let mut total = 0;
    let mut checked = Vec::new();
    for named in files {
        let shown = named.display();
        on_this_computer(&paths.project.join(named))?;
        // Links are followed first, so that the checks see the file that would be sent.
        let path = fs::canonicalize(paths.project.join(named))
            .map_err(|e| refused("gemini_file", format!("{shown} cannot be read ({e}).")))?;
        if !fs::metadata(&path)?.is_file() {
            return Err(refused("gemini_file", format!("{shown} is not a file.")));
        }
        let ours = path.starts_with(&own) && !path.starts_with(&talks);
        if ours
            || private(named)
            || private(&path)
            || apps.iter().any(|app| !app.as_os_str().is_empty() && path.starts_with(app))
        {
            return Err(refused(
                "gemini_secret",
                format!("{shown} is a place for credentials or private data, so it was not sent."),
            ));
        }
        let mut bytes = Vec::new();
        fs::File::open(&path)?.take(BIGGEST_FILE + 1).read_to_end(&mut bytes)?;
        let size = bytes.len() as u64;
        total += size;
        if size > BIGGEST_FILE || total > MOST_BYTES {
            return Err(refused("gemini_file", format!("{shown} is too big: 50 MB per file and 70 MB together fit.")));
        }
        let text = as_text(&bytes);
        if holds_secret(&text) {
            return Err(refused(
                "gemini_secret",
                format!("{shown} holds what looks like a password or key, so it was not sent."),
            ));
        }
        // Gemini takes text as UTF-8 only.
        let bytes = if is_utf16(&bytes) { text.into_bytes() } else { bytes };
        if mime(&path.to_string_lossy(), &bytes).is_none() {
            return Err(refused(
                "gemini_file",
                format!("{shown} is not text, a PDF, a picture, sound or video, so it cannot be checked or sent."),
            ));
        }
        let outside = !path.starts_with(&talks) && (whole_home || !path.starts_with(&project));
        checked.push(Checked { path, bytes, outside });
    }
    Ok(checked)
}

fn is_utf16(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff])
}

/// What a search for credentials can read, also in files that are not UTF-8.
fn as_text(bytes: &[u8]) -> String {
    if is_utf16(bytes) {
        let little = bytes[0] == 0xff;
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| if little { u16::from_le_bytes(*two) } else { u16::from_be_bytes(*two) })
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).replace('\0', "")
    }
}

/// Names under which programs keep credentials.
fn private(path: &Path) -> bool {
    let inside = path.components().any(|part| match part {
        Component::Normal(name) => {
            let name = name.to_string_lossy().to_lowercase();
            [".ssh", ".aws", ".gnupg", ".azure", ".kube", ".docker", ".password-store", ".gcloud", "gcloud"]
                .contains(&name.as_str())
        }
        _ => false,
    });
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let env = matches!(name.as_str(), ".env" | ".envrc")
        || name.ends_with(".env")
        || (name.starts_with(".env.") && !name.ends_with(".example") && !name.ends_with(".sample"))
        || ((name.starts_with("service-account") || name.starts_with("service_account")) && name.ends_with(".json"))
        || name.contains(".tfstate");
    let known = [
        ".credentials.json",
        "credentials.json",
        "credentials",
        ".netrc",
        "_netrc",
        ".npmrc",
        ".pypirc",
        ".git-credentials",
        ".claude.json",
        "login data",
        "cookies",
        "key4.db",
        "logins.json",
        "wallet.dat",
        "client_secret.json",
        "auth.json",
        "oauth_creds.json",
        "google_accounts.json",
        "application_default_credentials.json",
        "hosts.yml",
        "local state",
        "web data",
        ".bash_history",
        ".zsh_history",
        ".python_history",
        ".psql_history",
        ".mysql_history",
        "consolehost_history.txt",
        ".pgpass",
        ".my.cnf",
        ".htpasswd",
        ".vault-token",
        ".terraformrc",
        "terraform.tfvars",
        "secrets.json",
        "secrets.yml",
        "secrets.yaml",
        "secrets.toml",
    ];
    let ending = [".pem", ".key", ".p12", ".pfx", ".ppk", ".jks", ".keystore", ".kdbx", ".ovpn"];
    inside
        || env
        || known.contains(&name.as_str())
        || (name.starts_with("id_") && !name.contains('.'))
        || ending.iter().any(|end| name.ends_with(end))
}

/// The folder a conversation keeps its files in, also the only place where Google's program works.
pub struct Folder {
    root: PathBuf,
}

/// Every file with its size and time, to see later what is new.
pub type Seen = HashMap<PathBuf, (u64, Option<SystemTime>)>;

impl Folder {
    pub fn open(root: &Path) -> Result<Folder> {
        fs::create_dir_all(root)?;
        Ok(Folder { root: root.to_owned() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Writes the files in and returns the names they have here.
    pub fn take_in(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for (name, bytes) in files {
            match self.put(name, bytes) {
                Ok(name) => names.push(name),
                Err(why) => {
                    self.drop_files(&names)?;
                    return Err(why);
                }
            }
        }
        Ok(names)
    }

    pub fn drop_files(&self, names: &[String]) -> std::io::Result<()> {
        names.iter().try_for_each(|name| fs::remove_file(self.root.join(name)))
    }

    /// Writes a new file. The name may come from Gemini: it stays in this folder and replaces nothing.
    pub fn put(&self, name: &str, bytes: &[u8]) -> Result<String> {
        let name = safe_name(name);
        let (stem, ending) = match name.rsplit_once('.') {
            Some((stem, ending)) if !stem.is_empty() => (stem.to_owned(), format!(".{ending}")),
            _ => (name.clone(), String::new()),
        };
        for n in 1..1000 {
            let name = if n == 1 { name.clone() } else { format!("{stem}-{n}{ending}") };
            match OpenOptions::new().write(true).create_new(true).open(self.root.join(&name)) {
                Ok(mut file) => {
                    file.write_all(bytes)?;
                    return Ok(name);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(refused("gemini_file", format!("There are too many files named {name} in this conversation.")))
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        Ok(fs::read(self.root.join(safe_name(name)))?)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn look(&self) -> Seen {
        let mut seen = Seen::new();
        walk(&self.root, DEEPEST, &mut seen);
        seen
    }

    /// The files that are new or changed since `before`, in the order of their names.
    pub fn new_since(&self, before: &Seen) -> Vec<PathBuf> {
        let mut new: Vec<PathBuf> = self
            .look()
            .into_iter()
            .filter(|(path, about)| before.get(path) != Some(about))
            .map(|(path, _)| path)
            .collect();
        new.sort();
        new.truncate(MOST_RECEIVED);
        new
    }
}

/// Links are left out: they could lead to a file that is not Gemini's to give.
fn walk(folder: &Path, deeper: usize, seen: &mut Seen) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        // `DirEntry::metadata` does not follow links.
        let Ok(about) = entry.metadata() else { continue };
        if about.is_dir() && !hidden && deeper > 0 {
            walk(&entry.path(), deeper - 1, seen);
        } else if about.is_file() {
            seen.insert(entry.path(), (about.len(), about.modified().ok()));
        }
    }
}

/// A plain file name that every system takes, whatever was asked for.
fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"|?*"#.contains(c) || unseen(c) || matches!(c, '\u{200c}' | '\u{200d}') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_start_matches('.').trim_end_matches(['.', ' ']);
    // The ending says what the file is, so a long name is shortened in front of it.
    let short: String = match clean.rsplit_once('.') {
        Some((stem, ending)) if ending.chars().count() <= 12 => {
            format!("{}.{ending}", stem.chars().take(100).collect::<String>())
        }
        _ => clean.chars().take(100).collect(),
    };
    if short.is_empty() || short == "." {
        "file".to_owned()
    } else if is_device(&short) {
        format!("_{short}")
    } else {
        short
    }
}

/// The type the API wants with a file; `None` for one it cannot read.
pub fn mime(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let known = match ending.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "mp3" => "audio/mp3",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "aiff" => "audio/aiff",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mpeg" | "mpg" => "video/mpeg",
        _ => "",
    };
    if !known.is_empty() {
        Some(known)
    } else if std::str::from_utf8(bytes).is_ok() {
        Some("text/plain")
    } else {
        None
    }
}

/// The ending for a file that came without a name.
pub fn ending(mime: &str) -> &'static str {
    match mime.split(';').next().unwrap_or_default() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "audio/mp3" | "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "video/mp4" => "mp4",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => "bin",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_for_credentials_are_known_by_name() {
        for name in ["prod.env", ".envrc", "secrets.json", "service-account-1.json", "terraform.tfstate.backup"] {
            assert!(private(Path::new(name)), "{name}");
        }
        assert!(!private(Path::new(".env.example")) && !private(Path::new("environment.md")));
        assert_eq!(safe_name("a\u{202e}b\u{200d}c\u{3164}.txt"), "a_b_c_.txt");
    }
}
