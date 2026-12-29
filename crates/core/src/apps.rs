// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lets other AI apps use the archive: each keeps a list of MCP servers in a settings file of its own.

use std::path::{Path, PathBuf};

use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use jsonc_parser::{ParseOptions, json};
use serde::Serialize;
use serde_json::Value;
use toml_edit::{DocumentMut, Item, Table};

use crate::error::{Error, Result, refused};
use crate::paths::Paths;
use crate::settings_file::{SettingsFile, replace};
use crate::setup::{self, SERVER};

/// Marks that the connections were made once; from then on they are the user's choice.
const CONNECTED_ONCE: &str = "connected-once";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
    Gemini,
    Antigravity,
    OpenCode,
}

/// What is known about one app on this computer.
#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether the app has a settings folder here.
    pub found: bool,
    pub connected: bool,
}

impl App {
    pub const ALL: [App; 6] =
        [App::ClaudeCode, App::ClaudeDesktop, App::Codex, App::Gemini, App::Antigravity, App::OpenCode];

    pub fn id(self) -> &'static str {
        match self {
            App::ClaudeCode => "claude-code",
            App::ClaudeDesktop => "claude-desktop",
            App::Codex => "codex",
            App::Gemini => "gemini",
            App::Antigravity => "antigravity",
            App::OpenCode => "opencode",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            App::ClaudeCode => "Claude Code",
            App::ClaudeDesktop => "Claude Desktop",
            App::Codex => "ChatGPT, Codex",
            App::Gemini => "Gemini CLI",
            App::Antigravity => "Antigravity",
            App::OpenCode => "OpenCode",
        }
    }

    pub fn from_id(id: &str) -> Result<App> {
        let id = if id == "chatgpt" { "codex" } else { id };
        App::ALL
            .into_iter()
            .find(|app| app.id() == id)
            .ok_or_else(|| refused("no_app", format!("Antimatter does not know the app \"{id}\".")))
    }

    pub fn found(self, paths: &Paths) -> bool {
        let apps = &paths.apps;
        match self {
            App::ClaudeCode => paths.claude.is_dir() || paths.claude_json.is_file(),
            App::ClaudeDesktop => apps.claude_desktop.iter().any(|p| p.is_dir()),
            App::Codex => apps.codex.is_dir(),
            App::Gemini => apps.gemini.is_dir(),
            App::Antigravity => ["config", "antigravity"].iter().any(|p| apps.gemini.join(p).is_dir()),
            App::OpenCode => apps.opencode.is_dir(),
        }
    }

    /// The settings file that lists the MCP servers.
    pub(crate) fn file(self, paths: &Paths) -> PathBuf {
        let apps = &paths.apps;
        match self {
            App::ClaudeCode => paths.claude_json.clone(),
            App::ClaudeDesktop => {
                const NAME: &str = "claude_desktop_config.json";
                let folders = &apps.claude_desktop;
                let used = folders.iter().find(|p| p.join(NAME).is_file());
                used.or_else(|| folders.iter().find(|p| p.is_dir())).map(|p| p.join(NAME)).unwrap_or_default()
            }
            App::Codex => apps.codex.join("config.toml"),
            App::Gemini => apps.gemini.join("settings.json"),
            App::Antigravity => apps.gemini.join("config/mcp_config.json"),
            App::OpenCode => {
                let commented = apps.opencode.join("opencode.jsonc");
                if commented.is_file() { commented } else { apps.opencode.join("opencode.json") }
            }
        }
    }

    /// The key under which the settings file lists the servers.
    pub(crate) fn servers(self) -> &'static str {
        match self {
            App::Codex => "mcp_servers",
            App::OpenCode => "mcp",
            _ => "mcpServers",
        }
    }
}

/// Every app Antimatter can be used from, also those that are not on this computer.
pub fn list(paths: &Paths) -> Vec<Link> {
    App::ALL
        .into_iter()
        .map(|app| Link { id: app.id(), name: app.name(), found: app.found(paths), connected: connected(paths, app) })
        .collect()
}

/// Whether the app starts the installed program. A file that cannot be read counts as no.
pub fn connected(paths: &Paths, app: App) -> bool {
    let exe = setup::program(paths);
    if app == App::ClaudeCode {
        return setup::connected(paths);
    }
    exe.is_file()
        && app.found(paths)
        && SettingsFile::read(&app.file(paths)).and_then(|f| starts(&f, app)).is_ok_and(|c| c.is_some_and(|c| c == exe))
}

/// Connects the app to the program at `from`, which is copied into Antimatter's folder.
pub fn connect(paths: &Paths, app: App, from: &Path) -> Result<()> {
    if app == App::ClaudeCode {
        return setup::install(paths, from);
    }
    if !app.found(paths) {
        return Err(refused("app_missing", format!("{} was not found on this computer.", app.name())));
    }
    let exe = setup::program(paths);
    let file = SettingsFile::read(&app.file(paths))?;
    // The new text is ready before the program is copied: damaged settings stop everything.
    let text = with_server(&file, app, &exe.to_string_lossy())?;
    setup::copy_program(from, &exe)?;
    file.save(&text)
}

/// What the installer does. The first time every app found here is connected; later only those that still
/// are get the new program, so that what the user disconnected stays disconnected.
pub fn set_up(paths: &Paths, from: &Path) -> Result<Vec<(App, Result<()>)>> {
    let connected: Vec<App> = App::ALL.into_iter().filter(|app| connected(paths, *app)).collect();
    if connected.is_empty() && !paths.home.join(CONNECTED_ONCE).exists() {
        return connect_found(paths, from);
    }
    setup::copy_program(from, &setup::program(paths))?;
    Ok(connected.into_iter().map(|app| (app, connect(paths, app, from))).collect())
}

/// The next [`set_up`] connects everything again, as on a new computer.
pub fn start_over(paths: &Paths) -> Result<()> {
    match std::fs::remove_file(paths.home.join(CONNECTED_ONCE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Connects every app found on this computer. One that refuses does not keep the others from it.
pub fn connect_found(paths: &Paths, from: &Path) -> Result<Vec<(App, Result<()>)>> {
    let done: Vec<_> =
        App::ALL.into_iter().filter(|app| app.found(paths)).map(|app| (app, connect(paths, app, from))).collect();
    if done.iter().any(|(_, result)| result.is_ok()) {
        replace(&paths.home.join(CONNECTED_ONCE), b"", || Ok(()))?;
    }
    Ok(done)
}

/// Connects everything at the first start of the app, for systems whose installer cannot do it.
/// Whoever took a connection out on purpose keeps it that way.
pub fn connect_first_time(paths: &Paths, from: &Path) -> Result<()> {
    if paths.home.join(CONNECTED_ONCE).exists() || App::ALL.into_iter().any(|app| connected(paths, app)) {
        return Ok(());
    }
    connect_found(paths, from).map(drop)
}

/// Takes every connection out, before the program itself is removed.
pub fn disconnect_all(paths: &Paths) -> Vec<(App, Error)> {
    App::ALL
        .into_iter()
        .filter(|app| app.found(paths))
        .filter_map(|app| disconnect(paths, app).err().map(|e| (app, e)))
        .collect()
}

/// Brings the program and every connection up to the version at `from`.
pub fn update(paths: &Paths, from: &Path) -> Result<()> {
    for app in App::ALL.into_iter().filter(|app| connected(paths, *app)) {
        connect(paths, app, from)?;
    }
    Ok(())
}

/// Takes the connection out. The archive, the program and the other apps stay as they are.
pub fn disconnect(paths: &Paths, app: App) -> Result<()> {
    if app == App::ClaudeCode {
        return setup::uninstall(paths);
    }
    let file = SettingsFile::read(&app.file(paths))?;
    if file.is_new() { Ok(()) } else { file.save(&without_server(&file, app)?) }
}

pub(crate) fn parse_toml(file: &SettingsFile) -> Result<DocumentMut> {
    file.text()?.parse().map_err(|e: toml_edit::TomlError| file.damaged("TOML", &e.message()))
}

/// Keeps comments and layout. Gemini CLI and OpenCode allow comments in their JSON.
pub(crate) fn parse_json(file: &SettingsFile) -> Result<(CstRootNode, CstObject)> {
    let root = CstRootNode::parse(file.text()?, &ParseOptions::default()).map_err(|e| file.damaged("JSON", &e))?;
    let object = root.object_value_or_create().ok_or_else(|| file.damaged("JSON", &"not an object"))?;
    Ok((root, object))
}

/// The program the app starts for Antimatter, unless the entry is switched off.
fn starts(file: &SettingsFile, app: App) -> Result<Option<PathBuf>> {
    if app == App::Codex {
        let document = parse_toml(file)?;
        let entry = document.get(app.servers()).and_then(|s| s.get(SERVER));
        let on = entry.and_then(|e| e.get("enabled")).and_then(Item::as_bool).unwrap_or(true);
        let command = entry.and_then(|e| e.get("command")).and_then(Item::as_str);
        return Ok(command.filter(|_| on).map(PathBuf::from));
    }
    let (_, settings) = parse_json(file)?;
    let settings = settings.to_serde_value().unwrap_or_default();
    let entry = &settings[app.servers()][SERVER];
    let command = if app == App::OpenCode { &entry["command"][0] } else { &entry["command"] };
    let on = entry["enabled"] != Value::Bool(false);
    Ok(command.as_str().filter(|_| on).map(PathBuf::from))
}

/// The settings with the server in them. What the user added to the entry, such as a time limit, stays.
fn with_server(file: &SettingsFile, app: App, command: &str) -> Result<String> {
    if app == App::Codex {
        let mut document = parse_toml(file)?;
        let mut group = Table::new();
        group.set_implicit(true);
        let servers = document.entry(app.servers()).or_insert(Item::Table(group));
        let servers = servers.as_table_like_mut().ok_or_else(|| file.odd(app.servers()))?;
        let entry = servers.entry(SERVER).or_insert(Item::Table(Table::new()));
        let entry = entry.as_table_like_mut().ok_or_else(|| file.odd(SERVER))?;
        entry.insert("command", toml_edit::value(command));
        entry.insert("args", toml_edit::value(toml_edit::Array::from_iter(["serve"])));
        entry.remove("enabled");
        return Ok(document.to_string());
    }
    let (root, settings) = parse_json(file)?;
    let servers = object(file, &settings, app.servers())?;
    let entry = object(file, &servers, SERVER)?;
    if app == App::OpenCode {
        put(&entry, "type", json!("local"));
        put(&entry, "command", json!([command, "serve"]));
        put(&entry, "enabled", json!(true));
    } else {
        put(&entry, "command", json!(command));
        put(&entry, "args", json!(["serve"]));
    }
    let mut text = root.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

fn without_server(file: &SettingsFile, app: App) -> Result<String> {
    without(file, app, SERVER)
}

/// The settings without the server of that name.
pub(crate) fn without(file: &SettingsFile, app: App, name: &str) -> Result<String> {
    if app == App::Codex {
        let mut document = parse_toml(file)?;
        if let Some(servers) = document.get_mut(app.servers()).and_then(Item::as_table_like_mut) {
            servers.remove(name);
        }
        return Ok(document.to_string());
    }
    let (root, settings) = parse_json(file)?;
    if let Some(entry) = settings.object_value(app.servers()).and_then(|s| s.get(name)) {
        entry.remove();
    }
    Ok(root.to_string())
}

/// The object under `key`, made when it is missing or null.
pub(crate) fn object(file: &SettingsFile, parent: &CstObject, key: &str) -> Result<CstObject> {
    if parent.get(key).and_then(|p| p.value()).is_some_and(|v| v.as_null_keyword().is_some()) {
        return Ok(parent.object_value_or_set(key));
    }
    parent.object_value_or_create(key).ok_or_else(|| file.odd(key))
}

fn put(entry: &CstObject, key: &str, value: CstInputValue) {
    match entry.get(key) {
        Some(old) => old.set_value(value),
        None => {
            entry.append(key, value);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use super::*;
    use crate::paths::AppFolders;

    /// A computer with every app on it, none of them connected.
    pub(crate) fn computer(root: &Path) -> (Paths, PathBuf) {
        let user = root.join("user");
        let paths = Paths {
            home: root.join("home"),
            claude: user.join(".claude"),
            claude_json: user.join(".claude.json"),
            app_data: Vec::new(),
            apps: AppFolders {
                claude_desktop: vec![user.join("missing"), user.join("Claude")],
                codex: user.join(".codex"),
                gemini: user.join(".gemini"),
                opencode: user.join("opencode"),
            },
            project: root.to_owned(),
        };
        for folder in [".claude", "Claude", ".codex", ".gemini/config", "opencode"] {
            fs::create_dir_all(user.join(folder)).unwrap();
        }
        let program = root.join("program");
        fs::write(&program, "program").unwrap();
        (paths, program)
    }

    fn names(paths: &Paths) -> Vec<&'static str> {
        list(paths).into_iter().filter(|l| l.connected).map(|l| l.id).collect()
    }

    #[test]
    fn each_app_is_connected_and_disconnected_without_touching_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let (paths, program) = computer(folder.path());
        for app in App::ALL {
            assert!(app.found(&paths) && names(&paths).is_empty());
            connect(&paths, app, &program).unwrap();
            assert_eq!(names(&paths), [app.id()]);
            disconnect(&paths, app).unwrap();
        }
        for app in App::ALL {
            connect(&paths, app, &program).unwrap();
        }
        assert_eq!(names(&paths).len(), App::ALL.len());
        disconnect(&paths, App::Gemini).unwrap();
        assert!(!names(&paths).contains(&"gemini") && names(&paths).len() == App::ALL.len() - 1);
    }

    #[test]
    fn everything_is_connected_once_and_never_again_against_the_users_will() {
        let dir = tempfile::tempdir().unwrap();
        let (paths, program) = computer(dir.path());
        fs::write(App::Codex.file(&paths), "not toml [").unwrap();
        let done = connect_found(&paths, &program).unwrap();
        assert_eq!(done.iter().filter(|(_, result)| result.is_err()).count(), 1);
        assert!(App::ALL.into_iter().all(|app| connected(&paths, app) == (app != App::Codex)));

        fs::remove_file(App::Codex.file(&paths)).unwrap();
        assert!(disconnect_all(&paths).is_empty());
        connect_first_time(&paths, &program).unwrap();
        assert!(names(&paths).is_empty());
        assert!(set_up(&paths, &program).unwrap().is_empty() && names(&paths).is_empty());

        start_over(&paths).unwrap();
        connect_first_time(&paths, &program).unwrap();
        assert_eq!(names(&paths).len(), App::ALL.len());
        disconnect(&paths, App::Gemini).unwrap();
        assert_eq!(set_up(&paths, &program).unwrap().len(), App::ALL.len() - 1);
        assert!(!names(&paths).contains(&"gemini"));
    }

    #[test]
    fn comments_and_other_servers_survive_in_every_format() {
        let folder = tempfile::tempdir().unwrap();
        let (paths, program) = computer(folder.path());
        let toml = "# mine\nmodel = \"x\" # why\n\n[mcp_servers.other]\ncommand = 'y'\n\n[windows]\nsandbox = \"on\"\n";
        let jsonc = "{\n  // mine\n  \"theme\": \"dark\",\n  \"mcp\": {\n    \"other\": {\"type\": \"local\"}, // why\n  }\n}\n";
        let plain = "{\"mcpServers\":{\"other\":{\"command\":\"y\"}},\"n\":1.50}\n";
        let commented = paths.apps.opencode.join("opencode.jsonc");
        fs::write(&commented, jsonc).unwrap();
        let files = [
            (App::Codex, App::Codex.file(&paths), toml),
            (App::OpenCode, commented, jsonc),
            (App::ClaudeDesktop, App::ClaudeDesktop.file(&paths), plain),
        ];
        for (app, file, before) in files {
            fs::write(&file, before).unwrap();
            connect(&paths, app, &program).unwrap();
            let once = fs::read_to_string(&file).unwrap();
            for piece in ["other", "mine", "why", "sandbox = \"on\"", "1.50"].iter().filter(|p| before.contains(**p)) {
                assert!(once.contains(piece), "{piece} is gone from {once}");
            }
            assert!(connected(&paths, app));
            connect(&paths, app, &program).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), once);
            disconnect(&paths, app).unwrap();
            let after = SettingsFile::read(&file).unwrap();
            assert!(starts(&after, app).unwrap().is_none());
            assert!(after.text().unwrap().contains("other"));
        }
    }

    #[test]
    fn a_config_written_in_any_way_stays_valid() {
        let folder = tempfile::tempdir().unwrap();
        let (paths, program) = computer(folder.path());
        let file = App::Codex.file(&paths);
        for before in [
            "mcp_servers.other.command = \"y\"\nmodel = \"x\"\n",
            "mcp_servers = { other = { command = \"y\" } }\nmodel = \"x\"\n",
            "\u{feff}model = \"x\"\n[mcp_servers]\nother = { command = \"y\" }\n[a]\nb = 1\n",
        ] {
            fs::write(&file, before).unwrap();
            connect(&paths, App::Codex, &program).unwrap();
            let after = fs::read_to_string(&file).unwrap();
            let read: DocumentMut = after.trim_start_matches('\u{feff}').parse().unwrap();
            assert_eq!(read["model"].as_str(), Some("x"), "{after}");
            assert_eq!(read["mcp_servers"]["other"]["command"].as_str(), Some("y"), "{after}");
            assert!(connected(&paths, App::Codex), "{after}");
        }
    }

    #[test]
    fn additions_to_the_entry_stay_and_a_switched_off_one_comes_back_on() {
        let folder = tempfile::tempdir().unwrap();
        let (paths, program) = computer(folder.path());
        connect(&paths, App::Codex, &program).unwrap();
        let file = App::Codex.file(&paths);
        let mut text = fs::read_to_string(&file).unwrap();
        text.push_str("startup_timeout_sec = 20\nenabled = false\n");
        fs::write(&file, text).unwrap();
        assert!(!connected(&paths, App::Codex));
        connect(&paths, App::Codex, &program).unwrap();
        assert!(connected(&paths, App::Codex));
        assert!(fs::read_to_string(&file).unwrap().contains("startup_timeout_sec = 20"));
    }

    #[test]
    fn damaged_or_missing_apps_are_refused_before_anything_changes() {
        let folder = tempfile::tempdir().unwrap();
        let (mut paths, program) = computer(folder.path());
        for (app, text) in [(App::Codex, "[mcp_servers"), (App::Antigravity, "{\"a\":"), (App::Gemini, "[]")] {
            fs::write(app.file(&paths), text).unwrap();
            assert!(connect(&paths, app, &program).is_err());
            assert!(disconnect(&paths, app).is_err());
            assert_eq!(fs::read_to_string(app.file(&paths)).unwrap(), text);
        }
        fs::write(App::Gemini.file(&paths), "{\"mcpServers\": 3}").unwrap();
        assert!(connect(&paths, App::Gemini, &program).is_err());
        paths.apps = AppFolders::default();
        assert!(App::ALL.into_iter().skip(1).all(|app| !app.found(&paths) && connect(&paths, app, &program).is_err()));
        assert!(!paths.home.exists());
    }
}
