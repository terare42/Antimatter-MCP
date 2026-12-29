// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Connects Antimatter to Claude Code and takes it out again. Other apps are in [`crate::apps`].

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Result, refused};
use crate::memo;
use crate::paths::Paths;
use crate::settings_file::{SettingsFile, replace};
use serde_json::{Map, Value, json};

/// The skills that come with Antimatter, by the name of their folder.
const SKILLS: [(&str, &str); 2] = [
    ("antimatter", include_str!("../skill/SKILL.md")),
    ("antimatter-find-skilld", include_str!("../skill/find/SKILL.md")),
];
/// The hooks and how many seconds Claude Code waits for each.
const HOOKS: [(&str, u32); 5] =
    [("SessionStart", 30), ("UserPromptSubmit", 10), ("PreToolUse", 5), ("PostToolUseFailure", 10), ("PreCompact", 60)];
/// The name every app shows for the server.
pub(crate) const SERVER: &str = "Antimatter";

/// Where the installed program is.
pub fn program(paths: &Paths) -> PathBuf {
    paths.home.join("bin").join(format!("antimatter{EXE_SUFFIX}"))
}

fn skill(paths: &Paths, name: &str) -> PathBuf {
    paths.claude.join("skills").join(name).join("SKILL.md")
}

/// A copy of the skill as Antimatter wrote it, to tell whether the user changed theirs.
fn written_skill(paths: &Paths, name: &str) -> PathBuf {
    paths.home.join("written").join(format!("{name}.md"))
}

/// A skill that somebody edited is kept next to the file before the file is replaced or removed.
fn keep_edited_skill(paths: &Paths, name: &str, next: Option<&str>) -> Result<()> {
    let file = skill(paths, name);
    let now = match fs::read(&file) {
        Ok(now) => now,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let ours = next.is_some_and(|text| text.as_bytes() == now)
        || fs::read(written_skill(paths, name)).is_ok_and(|written| written == now);
    if ours { Ok(()) } else { replace(&file.with_extension("md.antimatter-backup"), &now, || Ok(())) }
}

/// The instructions Claude Code reads at the start of every session.
fn memo_file(paths: &Paths) -> PathBuf {
    paths.claude.join("CLAUDE.md")
}

/// Connects the program at `from`, which is copied into Antimatter's folder.
pub fn install(paths: &Paths, from: &Path) -> Result<()> {
    let exe = program(paths);
    // Every file is read before anything is written: a damaged one stops the whole installation.
    let notes = SettingsFile::read(&memo_file(paths))?;
    let with_block = memo::with_block(notes.text()?);
    let (mut servers, mut settings) =
        (Config::read(&paths.claude_json)?, Config::read(&paths.claude.join("settings.json"))?);
    let command = exe.to_string_lossy();
    servers
        .object("mcpServers")?
        .insert(SERVER.to_owned(), json!({"type": "stdio", "command": command, "args": ["serve"], "env": {}}));
    remove_hooks(&mut settings, &exe)?;
    let hooks = settings.object("hooks")?;
    for (event, seconds) in HOOKS {
        let mut entry =
            json!({"hooks": [{"type": "command", "command": command, "args": ["hook"], "timeout": seconds}]});
        if event == "PreToolUse" {
            entry["matcher"] = json!("Bash|PowerShell");
        }
        match hooks.entry(event).or_insert_with(|| json!([])) {
            Value::Array(list) => list.push(entry),
            nothing @ Value::Null => *nothing = json!([entry]),
            _ => {
                return Err(refused("odd_settings", format!("The {event} hooks in settings.json are not a list.")));
            }
        }
    }
    copy_program(from, &exe)?;
    for (name, text) in SKILLS {
        keep_edited_skill(paths, name, Some(text))?;
        replace(&skill(paths, name), text.as_bytes(), || Ok(()))?;
        replace(&written_skill(paths, name), text.as_bytes(), || Ok(()))?;
    }
    servers.write()?;
    settings.write()?;
    notes.save(&with_block)
}

/// Takes the connection out. The archive and the program stay.
pub fn uninstall(paths: &Paths) -> Result<()> {
    let notes = SettingsFile::read(&memo_file(paths))?;
    let without_block = memo::without_block(notes.text()?);
    let (mut servers, mut settings) =
        (Config::read(&paths.claude_json)?, Config::read(&paths.claude.join("settings.json"))?);
    if let Some(Value::Object(list)) = servers.data.get_mut("mcpServers") {
        list.shift_remove(SERVER);
    }
    remove_hooks(&mut settings, &program(paths))?;
    servers.write()?;
    settings.write()?;
    match without_block {
        Some(text) if text.trim().is_empty() => notes.remove()?,
        Some(text) => notes.save(&text)?,
        None => {}
    }
    for (name, _) in SKILLS {
        keep_edited_skill(paths, name, None)?;
        let file = skill(paths, name);
        if let Err(e) = fs::remove_file(&file)
            && e.kind() != ErrorKind::NotFound
        {
            return Err(e.into());
        }
        if let Some(folder) = file.parent() {
            let _ = fs::remove_dir(folder); // stays when the user put files of their own there
        }
    }
    Ok(())
}

/// Whether Claude Code starts the installed program.
pub fn connected(paths: &Paths) -> bool {
    let exe = program(paths);
    exe.is_file()
        && Config::read(&paths.claude_json).is_ok_and(|c| {
            c.data.get("mcpServers").is_some_and(|s| s[SERVER]["command"].as_str().is_some_and(|c| Path::new(c) == exe))
        })
}

/// Takes out this program's hooks and leaves everyone else's as they are.
fn remove_hooks(settings: &mut Config, exe: &Path) -> Result<()> {
    let Some(hooks) = settings.data.get_mut("hooks").filter(|h| !h.is_null()) else {
        return Ok(());
    };
    let hooks =
        hooks.as_object_mut().ok_or_else(|| refused("odd_settings", "\"hooks\" in settings.json is not an object."))?;
    let ours = |hook: &Value| hook["command"].as_str().is_some_and(|c| Path::new(c) == exe);
    for (event, _) in HOOKS {
        let Some(Value::Array(groups)) = hooks.get_mut(event) else {
            continue;
        };
        groups.retain_mut(|group| {
            let Some(Value::Array(list)) = group.get_mut("hooks") else {
                return true;
            };
            let before = list.len();
            list.retain(|h| !ours(h));
            !list.is_empty() || before == 0
        });
        if groups.is_empty() {
            hooks.shift_remove(event);
        }
    }
    Ok(())
}

/// Notes where the app's own programs are, so that an update can also be put in place from a chat.
pub fn keep_app_folder(paths: &Paths, folder: &Path) -> Result<()> {
    replace(&paths.home.join("app_folder"), folder.to_string_lossy().as_bytes(), || Ok(()))
}

pub fn app_folder(paths: &Paths) -> Option<PathBuf> {
    let folder = PathBuf::from(fs::read_to_string(paths.home.join("app_folder")).ok()?);
    (folder.is_absolute() && folder.is_dir()).then_some(folder)
}

/// A running program cannot be overwritten on Windows, but it can be renamed.
pub fn copy_program(from: &Path, to: &Path) -> Result<()> {
    if fs::canonicalize(from).ok() == fs::canonicalize(to).ok() && to.exists() {
        return Ok(());
    }
    let Some(folder) = to.parent() else {
        return Ok(());
    };
    fs::create_dir_all(folder)?;
    for old in fs::read_dir(folder)?.flatten() {
        if old.file_name().to_string_lossy().ends_with(".old") {
            let _ = fs::remove_file(old.path()); // still running; the next installation tries again
        }
    }
    let fresh = folder.join("antimatter.new");
    fs::copy(from, &fresh)?;
    let mut moved = None;
    if to.exists() {
        let aside = folder.join(format!("antimatter-{}.old", stamp()));
        fs::rename(to, &aside)?;
        moved = Some(aside);
    }
    if let Err(e) = fs::rename(&fresh, to) {
        if let Some(aside) = moved {
            let _ = fs::rename(aside, to);
        }
        return Err(e.into());
    }
    Ok(())
}

fn stamp() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}

/// One of Claude Code's own settings files.
struct Config {
    file: SettingsFile,
    data: Map<String, Value>,
}

impl Config {
    fn read(path: &Path) -> Result<Self> {
        let file = SettingsFile::read(path)?;
        let text = file.text()?;
        let data = if text.trim().is_empty() {
            Map::new()
        } else {
            serde_json::from_str(text).map_err(|e| file.damaged("JSON", &e))?
        };
        Ok(Config { file, data })
    }

    fn object(&mut self, key: &str) -> Result<&mut Map<String, Value>> {
        let value = self.data.entry(key).or_insert(Value::Null);
        if value.is_null() {
            *value = json!({});
        }
        value.as_object_mut().ok_or_else(|| self.file.odd(key))
    }

    fn write(&self) -> Result<()> {
        if self.file.is_new() && self.data.is_empty() {
            return Ok(());
        }
        let mut text = serde_json::to_string_pretty(&self.data)?;
        text.push('\n');
        self.file.save(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::AppFolders;

    fn paths(root: &Path) -> Paths {
        Paths {
            home: root.join("home"),
            claude: root.join("claude"),
            claude_json: root.join("claude.json"),
            app_data: Vec::new(),
            apps: AppFolders::default(),
            project: root.join("work"),
        }
    }

    fn source(p: &Paths) -> PathBuf {
        let file = p.project.join("program");
        fs::create_dir_all(&p.project).unwrap();
        fs::write(&file, "program").unwrap();
        file
    }

    fn json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn installing_twice_and_uninstalling_leaves_other_settings_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let settings = p.claude.join("settings.json");
        fs::create_dir_all(&p.claude).unwrap();
        let servers = json!({"z": 1, "mcpServers": {"other": {"command": "x"}}, "a": 2});
        let hooks =
            json!({"model": "opus", "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "mine"}]}]}});
        fs::write(&p.claude_json, serde_json::to_string_pretty(&servers).unwrap()).unwrap();
        fs::write(&settings, format!("\u{feff}{hooks}")).unwrap();
        fs::write(memo_file(&p), "# My rules\n\n- one\n").unwrap();

        install(&p, &source(&p)).unwrap();
        install(&p, &source(&p)).unwrap();

        let now = json(&settings);
        assert_eq!(now["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert_eq!(now["hooks"]["PreCompact"].as_array().unwrap().len(), 1);
        assert_eq!(json(&p.claude_json)["mcpServers"]["Antimatter"]["args"], json!(["serve"]));
        assert!(connected(&p));
        let notes = fs::read_to_string(memo_file(&p)).unwrap();
        assert!(notes.starts_with("# My rules\n\n- one\n"));
        assert_eq!(notes.matches("antimatter:start").count(), 1);
        for (name, text) in SKILLS {
            assert!(text.starts_with(&format!("---\nname: {name}\n")));
            assert!(skill(&p, name).is_file());
        }

        uninstall(&p).unwrap();
        assert!(!connected(&p));
        assert_eq!(json(&settings), hooks);
        assert_eq!(fs::read_to_string(memo_file(&p)).unwrap(), "# My rules\n\n- one\n");
        assert_eq!(serde_json::to_string(&json(&p.claude_json)).unwrap(), servers.to_string());
        assert!(SKILLS.iter().all(|(name, _)| !skill(&p, name).exists()));
    }

    #[test]
    fn a_skill_the_user_edited_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let from = source(&p);
        install(&p, &from).unwrap();
        let file = skill(&p, "antimatter");
        let kept = file.with_extension("md.antimatter-backup");
        install(&p, &from).unwrap();
        assert!(!kept.exists());
        fs::write(&file, "my own words").unwrap();
        install(&p, &from).unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), "my own words");
        fs::write(&file, "newer words").unwrap();
        uninstall(&p).unwrap();
        assert!(!file.exists());
        assert_eq!(fs::read_to_string(&kept).unwrap(), "newer words");
    }

    #[test]
    fn damaged_settings_stop_the_installation_before_anything_changes() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        fs::create_dir_all(&p.claude).unwrap();
        fs::write(&p.claude_json, "{}").unwrap();
        fs::write(p.claude.join("settings.json"), "{\"hooks\": ").unwrap();

        assert!(install(&p, &source(&p)).is_err());
        assert_eq!(fs::read_to_string(&p.claude_json).unwrap(), "{}");
        assert!(!p.home.exists() && !p.claude.join("skills").exists() && !memo_file(&p).exists());
    }

    #[test]
    fn installs_into_an_empty_folder() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        install(&p, &source(&p)).unwrap();
        assert_eq!(json(&p.claude.join("settings.json"))["hooks"].as_object().unwrap().len(), HOOKS.len());
        assert!(memo_file(&p).is_file());
        uninstall(&p).unwrap();
        assert!(!memo_file(&p).exists());
    }

    #[test]
    fn empty_entries_are_filled_and_the_first_backup_stays() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let settings = p.claude.join("settings.json");
        fs::create_dir_all(&p.claude).unwrap();
        fs::write(&p.claude_json, r#"{"mcpServers":null,"n":1}"#).unwrap();
        fs::write(&settings, r#"{"hooks":{"PreCompact":null}}"#).unwrap();
        install(&p, &source(&p)).unwrap();
        assert!(connected(&p));
        assert_eq!(json(&settings)["hooks"]["PreCompact"].as_array().unwrap().len(), 1);

        let mut now = json(&p.claude_json);
        now["n"] = json!(2);
        now["mcpServers"]["Antimatter"]["args"] = json!([]);
        fs::write(&p.claude_json, now.to_string()).unwrap();
        install(&p, &source(&p)).unwrap();
        assert_eq!(json(&dir.path().join("claude.json.antimatter-backup"))["n"], 1);

        fs::write(&settings, r#"{"hooks":null}"#).unwrap();
        install(&p, &source(&p)).unwrap();
        assert_eq!(json(&settings)["hooks"].as_object().unwrap().len(), HOOKS.len());
    }
}
