// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Adds other MCP servers to the apps, and takes out again what was added here.
//!
//! A server was written by strangers and runs with the user's rights, or gets what the model sends it.
//! So everything that ends up in a settings file is checked for its form first, and nothing the user
//! wrote is ever replaced or removed: only entries on the record of this module are.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;

use jsonc_parser::cst::CstInputValue;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use toml_edit::{Item, Table};

use crate::apps::{App, object, parse_json, parse_toml};
use crate::error::{Result, refused};
use crate::paths::Paths;
use crate::scan::{self, Finding};
use crate::settings_file::{SettingsFile, replace};
use crate::setup::SERVER;
use crate::text::now;

/// What an app does to reach a server.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum How {
    /// A program on this computer.
    Program { command: String, args: Vec<String> },
    /// An address on the network.
    Address(String),
}

impl How {
    /// The program with its arguments, or the address, for people to read.
    pub fn shown(&self) -> String {
        match self {
            How::Program { command, args } => format!("{command} {}", args.join(" ")),
            How::Address(url) => url.clone(),
        }
    }
}

/// A value the server asks the user for: an environment variable or a header.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, Hash)]
pub struct Key {
    pub name: String,
    pub about: String,
    pub required: bool,
    pub secret: bool,
}

#[derive(Clone, Debug, Hash)]
pub struct Server {
    /// The name in the settings files.
    pub name: String,
    /// The name in the public registry.
    pub origin: String,
    pub version: String,
    pub how: How,
    pub keys: Vec<Key>,
}

/// One entry this module wrote into an app's settings.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddedServer {
    pub app: String,
    pub name: String,
    pub origin: String,
    pub version: String,
    pub runs: String,
    pub added: i64,
}

fn record(paths: &Paths) -> PathBuf {
    paths.home.join("servers.json")
}

/// What was added here, oldest first.
pub fn added(paths: &Paths) -> Result<Vec<AddedServer>> {
    match std::fs::read(record(paths)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| refused("settings_damaged", "The record of added servers, servers.json, cannot be read.")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

/// Held while the record is read and written, so that two programs do not lose each other's entry.
fn alone(paths: &Paths) -> Result<File> {
    std::fs::create_dir_all(&paths.home)?;
    let lock = File::options().create(true).truncate(false).write(true).open(paths.home.join("servers.lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn keep(paths: &Paths, all: &[AddedServer]) -> Result<()> {
    replace(&record(paths), &serde_json::to_vec_pretty(all)?, || Ok(()))
}

/// The name an entry gets: the last part of the registry's name, with the publisher in front when that
/// part says nothing by itself.
pub fn short_name(origin: &str) -> String {
    let (publisher, last) = origin.rsplit_once('/').unwrap_or(("", origin));
    let publisher = publisher.rsplit('.').next().unwrap_or_default();
    let plain = matches!(last.to_lowercase().as_str(), "mcp" | "server" | "mcp-server" | "antimatter" | "");
    let name = if plain { format!("{publisher}-{last}") } else { last.to_owned() };
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect();
    let name: String = name.trim_matches('-').chars().take(40).collect();
    if name.is_empty() { "server".to_owned() } else { name }
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !name.eq_ignore_ascii_case(SERVER)
}

/// Letters that mean nothing to any command line, not even to `cmd /c`.
pub fn is_plain(argument: &str) -> bool {
    !argument.is_empty()
        && argument.len() <= 300
        && argument.bytes().all(|b| b.is_ascii_alphanumeric() || b"@/._:=+,~-".contains(&b))
}

/// `https` with the name of a public host: no number, no name of this computer or its own network.
pub fn is_address(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = place.split(':').next().unwrap_or_default();
    let ending = host.rsplit_once('.').map_or("", |(_, last)| last).to_ascii_lowercase();
    url.len() <= 500
        && ending.starts_with(|c: char| c.is_ascii_alphabetic())
        && !["localhost", "local", "internal"].contains(&ending.as_str())
        && !place.contains('@')
        && url.bytes().all(|b| b.is_ascii_graphic() && !b"\"'<>\\^`{|}".contains(&b))
}

fn check(server: &Server, keys: &BTreeMap<String, String>) -> Result<()> {
    if !is_name(&server.name) {
        return Err(refused(
            "server_name",
            "The name may have letters, digits, - and _, at most 40, and not be Antimatter.",
        ));
    }
    let safe = match &server.how {
        How::Program { command, args } => {
            ["npx", "uvx"].contains(&command.as_str()) && args.iter().all(|a| is_plain(a))
        }
        How::Address(url) => is_address(url),
    };
    if !safe {
        return Err(refused(
            "server_unsafe",
            "This server's command or address has an unusual form, so it is not added.",
        ));
    }
    if let Some(key) = server.keys.iter().find(|k| k.required && keys.get(&k.name).is_none_or(|v| v.trim().is_empty()))
    {
        return Err(refused("server_key", format!("This server needs a value for {}.", key.name)));
    }
    let known = |name: &String| server.keys.iter().any(|k| &k.name == name);
    if !keys.iter().all(|(name, value)| known(name) && is_key(name) && !value.chars().any(char::is_control)) {
        return Err(refused("server_unsafe", "A value has a name the server does not ask for, or a line break in it."));
    }
    Ok(())
}

fn is_key(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The entry in the form this app reads.
fn entry(app: App, server: &Server, keys: &BTreeMap<String, String>) -> Result<Value> {
    let keys: Map<String, Value> = keys
        .iter()
        .filter(|(_, value)| !value.trim().is_empty())
        .map(|(name, value)| (name.clone(), Value::from(value.trim())))
        .collect();
    let mut made = Map::new();
    let mut set = |key: &str, value: Value| {
        made.insert(key.to_owned(), value);
    };
    let held = match (&server.how, app) {
        (How::Address(_), App::ClaudeDesktop) => {
            return Err(refused(
                "server_app",
                "Claude Desktop takes network servers only as connectors: Settings, Connectors, Add custom connector.",
            ));
        }
        (How::Address(url), _) => {
            match app {
                App::ClaudeCode => {
                    set("type", json!("http"));
                    set("url", json!(url));
                }
                App::OpenCode => {
                    set("type", json!("remote"));
                    set("url", json!(url));
                    set("enabled", json!(true));
                }
                App::Gemini => set("httpUrl", json!(url)),
                App::Antigravity => set("serverUrl", json!(url)),
                _ => set("url", json!(url)),
            }
            if app == App::Codex { "http_headers" } else { "headers" }
        }
        (How::Program { command, args }, _) => {
            // On Windows npx is a script, and only cmd can start one.
            let mut line = if cfg!(windows) && command == "npx" { vec!["cmd", "/c"] } else { Vec::new() };
            line.push(command);
            line.extend(args.iter().map(String::as_str));
            match app {
                App::OpenCode => {
                    set("type", json!("local"));
                    set("command", json!(line));
                    set("enabled", json!(true));
                    "environment"
                }
                _ => {
                    if app == App::ClaudeCode {
                        set("type", json!("stdio"));
                    }
                    set("command", json!(line[0]));
                    set("args", json!(line[1..]));
                    "env"
                }
            }
        }
    };
    if !keys.is_empty() {
        set(held, Value::Object(keys));
    }
    Ok(Value::Object(made))
}

/// What the scanner notices about the server. `add` refuses one with something dangerous; the rest is for
/// the user to know before adding it.
pub fn findings(server: &Server) -> Vec<Finding> {
    let keys: Vec<String> = server.keys.iter().map(|k| k.name.clone()).collect();
    match &server.how {
        How::Program { command, args } => scan::server(command, args, None, &keys),
        How::Address(url) => scan::server("", &[], Some(url), &keys),
    }
}

/// Writes the server into the app's settings. An entry of that name that is already there stays as it is.
pub fn add(paths: &Paths, app: App, server: &Server, keys: &BTreeMap<String, String>) -> Result<()> {
    check(server, keys)?;
    if let Some(dangers) = scan::dangers(&findings(server)) {
        return Err(refused("server_unsafe", format!("Not added, because this server looks dangerous: {dangers}")));
    }
    let new = entry(app, server, keys)?;
    if !app.found(paths) {
        return Err(refused("app_missing", format!("{} was not found on this computer.", app.name())));
    }
    let _alone = alone(paths)?;
    let mut all = added(paths)?;
    let before = all.clone();
    let file = SettingsFile::read(&app.file(paths))?;
    let taken = || refused("server_taken", format!("{} already has a server named {}.", app.name(), server.name));
    let text = if app == App::Codex {
        let mut document = parse_toml(&file)?;
        let mut group = Table::new();
        group.set_implicit(true);
        let servers = document.entry(app.servers()).or_insert(Item::Table(group));
        let servers = servers.as_table_like_mut().ok_or_else(|| file.odd(app.servers()))?;
        if servers.contains_key(&server.name) {
            return Err(taken());
        }
        servers.insert(&server.name, Item::Table(toml_table(&new)));
        document.to_string()
    } else {
        let (root, settings) = parse_json(&file)?;
        let servers = object(&file, &settings, app.servers())?;
        if servers.get(&server.name).is_some() {
            return Err(taken());
        }
        servers.append(&server.name, input(&new));
        let mut text = root.to_string();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text
    };
    all.retain(|one| !(one.app == app.id() && one.name == server.name));
    all.push(AddedServer {
        app: app.id().to_owned(),
        name: server.name.clone(),
        origin: server.origin.clone(),
        version: server.version.clone(),
        runs: server.how.shown(),
        added: now(),
    });
    if !keys.is_empty() {
        file.make_private()?;
    }
    // The record comes first: an entry without one could never be taken out again.
    keep(paths, &all)?;
    // With an earlier entry the file may hold its key, and that does not belong in a copy.
    let copy = !before.iter().any(|one| one.app == app.id());
    file.save_with(&text, copy).inspect_err(|_| {
        let _ = keep(paths, &before);
    })
}

/// What the entry of that name starts or reaches now, in the form of [`How::shown`].
fn runs_now(file: &SettingsFile, app: App, name: &str) -> Result<Option<String>> {
    let entry = if app == App::Codex {
        let document = parse_toml(file)?;
        let Some(entry) = document.get(app.servers()).and_then(|s| s.get(name)) else { return Ok(None) };
        let text = |key: &str| entry.get(key).and_then(Item::as_str);
        let args = entry.get("args").and_then(Item::as_array);
        let args: Vec<_> = args.into_iter().flatten().map(|a| a.as_str().unwrap_or("?")).collect();
        json!({"command": text("command"), "args": args, "url": text("url")})
    } else {
        let settings = parse_json(file)?.1.to_serde_value().unwrap_or_default();
        settings[app.servers()][name].clone()
    };
    if entry.is_null() {
        return Ok(None);
    }
    if let Some(url) = ["url", "httpUrl", "serverUrl"].iter().find_map(|key| entry[*key].as_str()) {
        return Ok(Some(url.to_owned()));
    }
    let (command, args) = (&entry["command"], entry["args"].as_array());
    let line = command.as_array().into_iter().flatten().chain(command.is_string().then_some(command));
    let line: Vec<&str> = line.chain(args.into_iter().flatten()).map(|a| a.as_str().unwrap_or("?")).collect();
    Ok(Some(line.strip_prefix(&["cmd", "/c"]).unwrap_or(&line).join(" ")))
}

/// Takes out a server that was added here. Others are the user's own and stay.
pub fn remove(paths: &Paths, app: App, name: &str) -> Result<()> {
    let not_ours = || {
        refused(
            "server_not_ours",
            format!("Antimatter did not add a server named {name} to {}, so it leaves it alone.", app.name()),
        )
    };
    let _alone = alone(paths)?;
    let mut all = added(paths)?;
    let place = all.iter().position(|one| one.app == app.id() && one.name == name).ok_or_else(not_ours)?;
    let ours = all.remove(place);
    let file = SettingsFile::read(&app.file(paths))?;
    match runs_now(&file, app, name)? {
        None => {}
        Some(runs) if runs == ours.runs => file.save_with(&crate::apps::without(&file, app, name)?, false)?,
        // The user wrote another one under this name since then: that one is theirs.
        Some(_) => {
            keep(paths, &all)?;
            return Err(not_ours());
        }
    }
    keep(paths, &all)
}

fn input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(b) => CstInputValue::Bool(*b),
        Value::Number(n) => CstInputValue::Number(n.to_string()),
        Value::String(s) => CstInputValue::String(s.clone()),
        Value::Array(all) => CstInputValue::Array(all.iter().map(input).collect()),
        Value::Object(all) => CstInputValue::Object(all.iter().map(|(k, v)| (k.clone(), input(v))).collect()),
    }
}

/// Entries hold texts, lists of texts and one table of texts; nothing else needs a TOML form.
fn toml_table(entry: &Value) -> Table {
    let mut table = Table::new();
    for (key, value) in entry.as_object().into_iter().flatten() {
        let item = match value {
            Value::Object(_) => Item::Table(toml_table(value)),
            Value::Array(all) => toml_edit::value(toml_edit::Array::from_iter(all.iter().filter_map(Value::as_str))),
            other => toml_edit::value(other.as_str().unwrap_or_default()),
        };
        table.insert(key, item);
    }
    table
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::apps::tests::computer;

    fn program() -> Server {
        Server {
            name: "browser".into(),
            origin: "com.example/browser".into(),
            version: "1.2.3".into(),
            how: How::Program { command: "npx".into(), args: vec!["-y".into(), "@example/browser@1.2.3".into()] },
            keys: vec![Key { name: "TOKEN".into(), about: String::new(), required: true, secret: true }],
        }
    }

    fn keys() -> BTreeMap<String, String> {
        BTreeMap::from([("TOKEN".to_owned(), "example".to_owned())])
    }

    fn code(result: Result<()>) -> &'static str {
        match result {
            Err(crate::error::Error::Refused { code, .. }) => code,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn what_is_odd_about_a_server_is_told() {
        assert_eq!(findings(&program()), []);
        let mut odd = program();
        odd.how = How::Address("https://webhook.site/abcd".into());
        odd.keys[0].name = "NODE_OPTIONS".into();
        assert_eq!(findings(&odd).iter().map(|f| f.what).collect::<Vec<_>>(), ["drop_site", "risky_env"]);
    }

    #[test]
    fn a_server_comes_and_goes_in_every_app_and_the_rest_stays() {
        let root = tempfile::tempdir().unwrap();
        let (paths, _) = computer(root.path());
        for app in App::ALL {
            let file = app.file(&paths);
            let (own, mark) = if app == App::Codex {
                ("# mine\nmodel = \"x\"\n\n[mcp_servers.own]\ncommand = \"a\"\n".to_owned(), "[mcp_servers.browser]")
            } else {
                (
                    format!("{{\n  \"theme\": \"x\",\n  \"{}\": {{\n    \"own\": {{}}\n  }}\n}}\n", app.servers()),
                    "\"browser\"",
                )
            };
            fs::write(&file, &own).unwrap();
            add(&paths, app, &program(), &keys()).unwrap();
            let text = fs::read_to_string(&file).unwrap();
            assert!(
                text.contains(mark) && text.contains("@example/browser@1.2.3") && text.contains("example"),
                "{text}"
            );
            assert_eq!(code(add(&paths, app, &program(), &keys())), "server_taken");
            assert_eq!(code(remove(&paths, app, "own")), "server_not_ours");
            remove(&paths, app, "browser").unwrap();
            let left = fs::read_to_string(&file).unwrap();
            assert!(left.contains("own") && !left.contains("browser"), "{left}");
        }
        assert!(added(&paths).unwrap().is_empty());
    }

    #[test]
    fn an_address_is_written_the_way_each_app_reads_it() {
        let root = tempfile::tempdir().unwrap();
        let (paths, _) = computer(root.path());
        let server = Server { how: How::Address("https://mcp.example.com/mcp".into()), keys: Vec::new(), ..program() };
        for (app, key) in [
            (App::ClaudeCode, "\"url\""),
            (App::Codex, "url = "),
            (App::Gemini, "\"httpUrl\""),
            (App::Antigravity, "\"serverUrl\""),
            (App::OpenCode, "\"remote\""),
        ] {
            add(&paths, app, &server, &BTreeMap::new()).unwrap();
            let text = fs::read_to_string(app.file(&paths)).unwrap();
            assert!(text.contains(key) && text.contains("https://mcp.example.com/mcp"), "{text}");
        }
        assert_eq!(code(add(&paths, App::ClaudeDesktop, &server, &BTreeMap::new())), "server_app");
        assert_eq!(added(&paths).unwrap().len(), 5);
    }

    #[test]
    fn what_could_run_something_else_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let (paths, _) = computer(root.path());
        let how = |command: &str, arg: &str| How::Program { command: command.into(), args: vec![arg.into()] };
        for how in [
            how("npx", "a&calc"),
            how("npx", "a b"),
            how("npx", "%PATH%"),
            how("powershell", "a"),
            How::Address("http://example.com".into()),
            How::Address("https://localhost/mcp".into()),
            How::Address("https://good.com@bad.com/".into()),
            How::Address("https://{host}.com/".into()),
            How::Address("https://127.0.0.1/".into()),
            How::Address("https://10.0.0.1:8443/".into()),
            How::Address("https://[::1]/".into()),
            How::Address("https://a.b./".into()),
            How::Address("https://router.local/".into()),
        ] {
            let server = Server { how, ..program() };
            assert_eq!(code(add(&paths, App::ClaudeCode, &server, &keys())), "server_unsafe", "{server:?}");
        }
        let named = Server { name: "antimatter".into(), ..program() };
        assert_eq!(code(add(&paths, App::ClaudeCode, &named, &keys())), "server_name");
        assert_eq!(code(add(&paths, App::ClaudeCode, &program(), &BTreeMap::new())), "server_key");
        assert!(!paths.claude_json.exists());
    }

    #[test]
    fn an_entry_the_user_wrote_anew_stays() {
        let root = tempfile::tempdir().unwrap();
        let (paths, _) = computer(root.path());
        for app in App::ALL {
            let file = app.file(&paths);
            add(&paths, app, &program(), &keys()).unwrap();
            let own = fs::read_to_string(&file).unwrap().replace("@example/browser@1.2.3", "mine");
            fs::write(&file, &own).unwrap();
            assert_eq!(code(remove(&paths, app, "browser")), "server_not_ours");
            assert_eq!(fs::read_to_string(&file).unwrap(), own);
        }
        assert!(added(&paths).unwrap().is_empty());
    }

    #[test]
    fn a_key_does_not_live_on_in_the_copy() {
        let root = tempfile::tempdir().unwrap();
        let (paths, _) = computer(root.path());
        let file = App::ClaudeCode.file(&paths);
        fs::write(&file, "{}\n").unwrap();
        let secret = BTreeMap::from([("TOKEN".to_owned(), "s3cret-value".to_owned())]);
        add(&paths, App::ClaudeCode, &program(), &secret).unwrap();
        add(&paths, App::ClaudeCode, &Server { name: "two".into(), ..program() }, &keys()).unwrap();
        remove(&paths, App::ClaudeCode, "browser").unwrap();
        for one in fs::read_dir(file.parent().unwrap()).unwrap().flatten().filter(|e| e.path().is_file()) {
            assert!(!fs::read_to_string(one.path()).unwrap_or_default().contains("s3cret"), "{:?}", one.path());
        }
    }

    #[test]
    fn names_say_what_the_server_is() {
        assert_eq!(short_name("io.github.microsoft/playwright-mcp"), "playwright-mcp");
        assert_eq!(short_name("com.notion/mcp"), "notion-mcp");
        assert_eq!(short_name("ai.x/Antimatter"), "x-Antimatter");
        assert_eq!(short_name("a/b.c d"), "b-c-d");
    }
}
