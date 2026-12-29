// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brings a newer version of Antimatter, of whatever size, when the user presses the button.
//!
//! The publisher puts `update.json`, its signature `update.json.sig` and the programs side by side at one
//! address (`examples/publish.rs` makes them). The signature is checked against the key built into the
//! running program, so whoever controls the address or the connection still cannot hand out a program.

use std::env::consts::{ARCH, EXE_SUFFIX, OS};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use antimatter_core::error::{Result, refused};
use antimatter_core::paths::Paths;
use antimatter_core::setup::copy_program;
use ring::digest;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde_json::Value;

use crate::{agent, failed, text};

/// The GitHub repository whose newest release is the update, as `owner/name`, and the publisher's public key in
/// hexadecimal. While either is empty the app says that updates have no source yet. The repository has to be
/// public: the app asks without an account.
const REPOSITORY: &str = "terare42/Antimatter-MCP";
const KEY: &str = "05e745d649e1c17b53685bc67ff398434ccb7396f3a2a0fa1052e80103276bca";

/// The programs an update may replace, in the order they are put in place: the app is last, because
/// it is the one that starts anew and then brings the connections up to date.
const PROGRAMS: [&str; 2] = ["antimatter", "antimatter-app"];

/// One request may take this long. A larger download goes on with the next request where this one ended.
const ONE_REQUEST: Duration = Duration::from_secs(600);

/// Where updates come from and whose signature they need.
pub struct Source {
    address: String,
    key: Vec<u8>,
}

/// One program of an update.
struct Part {
    name: &'static str,
    address: String,
    size: u64,
    sha256: String,
}

/// A newer version, vouched for by the publisher.
pub struct Update {
    pub version: String,
    parts: Vec<Part>,
}

impl Update {
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|part| part.size).sum()
    }
}

/// GitHub leads this address to the newest release that is neither a draft nor a preview.
fn on_github(repository: &str) -> String {
    format!("https://github.com/{repository}/releases/latest/download/update.json")
}

fn folder(paths: &Paths) -> PathBuf {
    paths.home.join("update")
}

fn bad(why: &str) -> antimatter_core::error::Error {
    refused("bad_update", format!("The update was not installed: {why}."))
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// `1.2.3` as numbers, so that 0.10.0 is newer than 0.9.0.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

fn sha256(file: &Path) -> Result<String> {
    let (mut file, mut hash, mut chunk) = (File::open(file)?, digest::Context::new(&digest::SHA256), vec![0; 1 << 16]);
    loop {
        match file.read(&mut chunk)? {
            0 => return Ok(hash.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect()),
            n => hash.update(&chunk[..n]),
        }
    }
}

fn length(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |data| data.len())
}

impl Source {
    /// The source built into this program.
    pub fn ours() -> Result<Self> {
        match from_hex(KEY).filter(|key| key.len() == 32 && !REPOSITORY.is_empty()) {
            Some(key) => Ok(Source { address: on_github(REPOSITORY), key }),
            None => Err(refused("no_update_source", "This version does not know yet where updates are published.")),
        }
    }

    fn host(&self) -> &str {
        self.address.split('/').nth(2).unwrap_or(&self.address)
    }

    fn get(&self, address: &str) -> Result<String> {
        let answer = agent(Duration::from_secs(30)).get(address).call().map_err(|e| failed(self.host(), e))?;
        text(self.host(), answer)
    }

    /// The published version if it is newer than `current`. An older one is never offered: it could
    /// bring back a fault that has been put right since.
    pub fn check(&self, current: &str) -> Result<Option<Update>> {
        let list = self.get(&self.address)?;
        let signature = from_hex(&self.get(&format!("{}.sig", self.address))?).unwrap_or_default();
        UnparsedPublicKey::new(&ED25519, &self.key)
            .verify(list.as_bytes(), &signature)
            .map_err(|_| bad("its signature is not the publisher's"))?;

        let list: Value = serde_json::from_str(&list).map_err(|_| bad("its list cannot be read"))?;
        let version = list["version"].as_str().unwrap_or_default();
        let (new, now) = (numbers(version).ok_or_else(|| bad("its version cannot be read"))?, numbers(current));
        if now.is_none_or(|now| new <= now) {
            return Ok(None);
        }
        let system = format!("{OS}-{ARCH}");
        let Some(given) = list["systems"][&system].as_array() else {
            return Err(refused("no_update_here", format!("Version {version} was not published for {system}.")));
        };
        let parts = PROGRAMS.iter().map(|name| self.part(name, given)).collect::<Option<Vec<_>>>();
        let parts = parts.ok_or_else(|| bad("its list is incomplete"))?;
        Ok(Some(Update { version: version.to_owned(), parts }))
    }

    fn part(&self, name: &'static str, given: &[Value]) -> Option<Part> {
        let part = given.iter().find(|part| part["name"] == name)?;
        let (file, sha256) = (part["file"].as_str()?, part["sha256"].as_str()?);
        let is_hash = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        let is_name = !file.is_empty() && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        let (base, _) = self.address.rsplit_once('/')?;
        (is_hash && is_name).then_some(Part {
            name,
            address: format!("{base}/{file}"),
            size: part["size"].as_u64()?,
            sha256: sha256.to_ascii_lowercase(),
        })
    }

    /// Downloads what is still missing. What an interrupted download left behind is used again.
    /// `progress` is told how many bytes there are so far.
    pub fn fetch(&self, paths: &Paths, update: &Update, progress: &dyn Fn(u64)) -> Result<()> {
        let folder = folder(paths);
        fs::create_dir_all(&folder)?;
        for old in fs::read_dir(&folder)?.flatten() {
            if !update.parts.iter().any(|part| old.file_name() == part.sha256.as_str()) {
                let _ = fs::remove_file(old.path()); // of another version; only takes up room
            }
        }
        let mut before = 0;
        for part in &update.parts {
            let file = folder.join(&part.sha256);
            if length(&file) > part.size {
                fs::remove_file(&file)?;
            }
            while length(&file) < part.size {
                let had = length(&file);
                let ended = self.go_on(part, &file, &|so_far| progress(before + so_far));
                // Cut off half way is no reason to give up, but getting nowhere is.
                if length(&file) <= had {
                    ended?;
                    return Err(failed(self.host(), "the download does not go on"));
                }
            }
            if sha256(&file)? != part.sha256 {
                fs::remove_file(&file)?;
                return Err(bad("a downloaded file is damaged"));
            }
            before += part.size;
            progress(before);
        }
        Ok(())
    }

    /// One request for the rest of a file.
    fn go_on(&self, part: &Part, file: &Path, progress: &dyn Fn(u64)) -> Result<()> {
        let had = length(file);
        let mut request = agent(ONE_REQUEST).get(&part.address).header("accept-encoding", "identity");
        if had > 0 {
            request = request.header("range", format!("bytes={had}-"));
        }
        let answer = request.call().map_err(|e| failed(self.host(), e))?;
        let (mut out, mut so_far) = match answer.status().as_u16() {
            206 if had > 0 => (OpenOptions::new().append(true).open(file)?, had),
            200 => (File::create(file)?, 0),
            other => return Err(failed(self.host(), other)),
        };
        let mut rest = answer.into_body().into_reader().take(part.size - so_far);
        let mut chunk = vec![0; 1 << 16];
        loop {
            let n = match rest.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(failed(self.host(), e)),
            };
            out.write_all(&chunk[..n])?;
            so_far += n as u64;
            progress(so_far);
        }
    }
}

/// Puts the downloaded programs into the folder `to`. Running ones are moved aside, not stopped.
pub fn install(paths: &Paths, update: &Update, to: &Path) -> Result<()> {
    let folder = folder(paths);
    for part in &update.parts {
        let file = folder.join(&part.sha256);
        // They may have been lying there for a while since they were downloaded.
        if sha256(&file)? != part.sha256 {
            return Err(bad("a downloaded file is damaged"));
        }
        #[cfg(unix)]
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        copy_program(&file, &to.join(format!("{}{EXE_SUFFIX}", part.name)))?;
    }
    let _ = fs::remove_dir_all(folder); // only takes up room; the next update clears it
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;

    use super::*;

    const APP: usize = 3_000_000;

    /// A web server of one's own: files by name, and the ranges it was asked for.
    #[derive(Clone, Default)]
    struct Site {
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        asked: Arc<Mutex<Vec<String>>>,
        /// Hangs up after this many bytes of a body.
        cut: Option<usize>,
        no_ranges: bool,
    }

    impl Site {
        fn put(&self, name: &str, body: &[u8]) {
            self.files.lock().unwrap().insert(name.to_owned(), body.to_owned());
        }

        fn open(&self) -> String {
            let (listener, site) = (TcpListener::bind("127.0.0.1:0").unwrap(), self.clone());
            let address = format!("http://{}/update.json", listener.local_addr().unwrap());
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap())
                        .lines()
                        .map_while(|l| l.ok().filter(|l| !l.is_empty()))
                        .collect();
                    let name = lines[0].split(' ').nth(1).unwrap().trim_start_matches('/').to_owned();
                    let range =
                        lines.iter().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").map(str::to_owned));
                    let from: usize = range.as_deref().map_or(0, |r| r.trim_end_matches('-').parse().unwrap());
                    site.asked.lock().unwrap().push(format!("{name}@{from}"));
                    let from = if site.no_ranges { 0 } else { from };
                    let files = site.files.lock().unwrap();
                    let Some(body) = files.get(&name) else {
                        write!(stream, "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                            .unwrap();
                        continue;
                    };
                    let body = &body[from..];
                    let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                    write!(stream, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len())
                        .unwrap();
                    let _ = stream.write_all(&body[..body.len().min(site.cut.unwrap_or(usize::MAX))]);
                }
            });
            address
        }
    }

    struct Publisher(Ed25519KeyPair);

    impl Publisher {
        fn new() -> Self {
            let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
            Publisher(Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap())
        }

        fn publish(&self, site: &Site, version: &str) {
            let programs =
                [("antimatter", vec![1; 1000]), ("antimatter-app", (0..APP).map(|i| (i % 251) as u8).collect())];
            let parts: Vec<Value> = programs
                .iter()
                .map(|(name, body)| {
                    site.put(name, body);
                    let hash: String =
                        digest::digest(&digest::SHA256, body).as_ref().iter().map(|b| format!("{b:02x}")).collect();
                    json!({"name": name, "file": name, "size": body.len(), "sha256": hash})
                })
                .collect();
            let list = json!({"version": version, "systems": {format!("{OS}-{ARCH}"): parts}}).to_string();
            let signature: String = self.0.sign(list.as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect();
            site.put("update.json", list.as_bytes());
            site.put("update.json.sig", signature.as_bytes());
        }

        fn source(&self, site: &Site) -> Source {
            Source { address: site.open(), key: self.0.public_key().as_ref().to_owned() }
        }
    }

    fn paths(folder: &Path) -> Paths {
        Paths {
            home: folder.join("home"),
            claude: folder.join("claude"),
            claude_json: folder.join("claude.json"),
            app_data: Vec::new(),
            apps: antimatter_core::paths::AppFolders::default(),
            project: folder.to_owned(),
        }
    }

    fn code<T>(result: Result<T>) -> &'static str {
        match result {
            Err(antimatter_core::error::Error::Refused { code, .. }) => code,
            _ => "",
        }
    }

    #[test]
    fn a_newer_version_is_fetched_across_cut_connections_and_replaces_the_programs() {
        let dir = tempfile::tempdir().unwrap();
        let (paths, to) = (paths(dir.path()), dir.path().join("app"));
        fs::create_dir_all(&to).unwrap();
        fs::write(to.join(format!("antimatter{EXE_SUFFIX}")), "old").unwrap();
        let site = Site { cut: Some(1_300_000), ..Site::default() };
        let publisher = Publisher::new();
        publisher.publish(&site, "0.10.0");
        let source = publisher.source(&site);

        let update = source.check("0.9.0").unwrap().unwrap();
        assert_eq!((update.version.as_str(), update.size()), ("0.10.0", APP as u64 + 1000));
        let seen = RefCell::new(Vec::new());
        source.fetch(&paths, &update, &|n| seen.borrow_mut().push(n)).unwrap();
        assert!(seen.borrow().is_sorted());
        assert_eq!(seen.borrow().last(), Some(&update.size()));
        let resumed = |asked: &&String| asked.starts_with("antimatter-app@") && !asked.ends_with("@0");
        assert!(site.asked.lock().unwrap().iter().filter(resumed).count() >= 2);

        install(&paths, &update, &to).unwrap();
        assert_eq!(length(&to.join(format!("antimatter{EXE_SUFFIX}"))), 1000);
        assert_eq!(length(&to.join(format!("antimatter-app{EXE_SUFFIX}"))), APP as u64);
        assert!(!folder(&paths).exists());
    }

    #[test]
    #[ignore = "asks GitHub; run it after a change to the requests"]
    fn github_leads_to_the_newest_release_and_goes_on_from_the_middle_of_a_file() {
        let base = on_github("yt-dlp/yt-dlp").replace("update.json", "SHA2-256SUMS");
        let whole = agent(Duration::from_secs(30)).get(&base).call().unwrap().body_mut().read_to_string().unwrap();
        let mut rest = agent(Duration::from_secs(30)).get(&base).header("range", "bytes=100-").call().unwrap();
        assert_eq!(rest.status().as_u16(), 206);
        assert_eq!(rest.body_mut().read_to_string().unwrap(), whole[100..]);
    }

    #[test]
    fn the_same_or_an_older_version_is_not_offered() {
        let (site, publisher) = (Site::default(), Publisher::new());
        publisher.publish(&site, "0.9.0");
        let source = publisher.source(&site);
        assert!(source.check("0.9.0").unwrap().is_none());
        assert!(source.check("0.10.0").unwrap().is_none());
    }

    #[test]
    fn a_list_someone_else_changed_or_signed_is_refused() {
        let (site, publisher) = (Site::default(), Publisher::new());
        publisher.publish(&site, "1.0.0");
        let source = publisher.source(&site);
        let list = source.get(&source.address).unwrap();
        site.put("update.json", list.replace("1.0.0", "1.0.1").as_bytes());
        assert_eq!(code(source.check("0.1.0")), "bad_update");
        Publisher::new().publish(&site, "1.0.0");
        assert_eq!(code(source.check("0.1.0")), "bad_update");
    }

    #[test]
    fn a_program_that_is_not_the_signed_one_is_thrown_away() {
        let dir = tempfile::tempdir().unwrap();
        let (paths, site, publisher) = (paths(dir.path()), Site::default(), Publisher::new());
        publisher.publish(&site, "1.0.0");
        site.put("antimatter", &[2; 1000]);
        let source = publisher.source(&site);
        let update = source.check("0.1.0").unwrap().unwrap();
        assert_eq!(code(source.fetch(&paths, &update, &|_| ())), "bad_update");
        assert_eq!(fs::read_dir(folder(&paths)).unwrap().count(), 0);
    }

    #[test]
    fn a_server_that_cannot_go_on_does_not_keep_the_app_waiting_for_ever() {
        let dir = tempfile::tempdir().unwrap();
        let site = Site { cut: Some(1_300_000), no_ranges: true, ..Site::default() };
        let (paths, publisher) = (paths(dir.path()), Publisher::new());
        publisher.publish(&site, "1.0.0");
        let source = publisher.source(&site);
        let update = source.check("0.1.0").unwrap().unwrap();
        assert_eq!(code(source.fetch(&paths, &update, &|_| ())), "network");
    }
}
