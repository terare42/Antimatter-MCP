// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prepares an update for publishing. It uploads nothing.
//!
//!     cargo run -p antimatter-net --example publish -- new-key <key file>
//!     cargo run -p antimatter-net --example publish -- <key file> <folder with the two programs>
//!
//! The first makes the secret key and prints the public one, which belongs into `src/update.rs`. Whoever
//! has the key file can hand out updates: it never goes into the repository. The second writes the folder
//! `update` next to the programs; its files are attached to one GitHub release, see `release.py`.

use std::env::consts::{ARCH, EXE_SUFFIX, OS};
use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use ring::digest;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;

/// GitHub takes no larger file in a release.
const LARGEST: usize = 2 << 30;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn new_key(file: &Path) -> Result<(), Box<dyn Error>> {
    let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "no key could be made")?;
    // An existing key is never overwritten: without it no installed copy could be updated any more.
    OpenOptions::new().write(true).create_new(true).open(file)?.write_all(key.as_ref())?;
    let pair = Ed25519KeyPair::from_pkcs8(key.as_ref()).map_err(|_| "the new key cannot be read")?;
    println!("Public key: {}", hex(pair.public_key().as_ref()));
    Ok(())
}

fn publish(key: &Path, programs: &Path) -> Result<(), Box<dyn Error>> {
    let key = Ed25519KeyPair::from_pkcs8(&fs::read(key)?).map_err(|_| "this is not a key file")?;
    let (to, system) = (programs.join("update"), format!("{OS}-{ARCH}"));
    fs::create_dir_all(&to)?;
    let mut parts = Vec::new();
    for name in ["antimatter", "antimatter-app"] {
        let (body, file) =
            (fs::read(programs.join(format!("{name}{EXE_SUFFIX}")))?, format!("{name}-{system}{EXE_SUFFIX}"));
        if body.len() >= LARGEST {
            return Err(format!("{file} is too large for a GitHub release").into());
        }
        let hash = hex(digest::digest(&digest::SHA256, &body).as_ref());
        parts.push(json!({"name": name, "file": file, "size": body.len(), "sha256": hash}));
        fs::write(to.join(file), body)?;
    }
    let version = env!("CARGO_PKG_VERSION");
    let list = json!({"version": version, "systems": {system: parts}}).to_string();
    fs::write(to.join("update.json.sig"), hex(key.sign(list.as_bytes()).as_ref()))?;
    fs::write(to.join("update.json"), list)?;
    println!("Version {version} is ready to publish: {}", to.display());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new-key", file] => new_key(Path::new(file)),
        [key, programs] => publish(Path::new(key), Path::new(programs)),
        _ => Err("usage: publish new-key <key file> | publish <key file> <folder>".into()),
    }
}
