// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::env;
use std::path::{Path, PathBuf};

/// Folder name the Claude desktop app uses for sessions started without a project.
/// Each gets its own folder, so all of them count as one project.
pub const SCRATCH: &str = "scratch-workspaces";

/// Where the other apps keep their settings. Empty means that the app is not looked for.
#[derive(Clone, Debug, Default)]
pub struct AppFolders {
    /// Folders the Claude desktop app may use, the likeliest first: it depends on how it was installed.
    pub claude_desktop: Vec<PathBuf>,
    /// Codex and the ChatGPT desktop app share this one.
    pub codex: PathBuf,
    /// Gemini CLI; Antigravity keeps its settings in a folder inside it.
    pub gemini: PathBuf,
    pub opencode: PathBuf,
}

/// Every location Antimatter reads or writes. Tests point these at a temporary folder.
#[derive(Clone, Debug)]
pub struct Paths {
    /// Antimatter's own folder.
    pub home: PathBuf,
    /// Claude Code's folder, usually `~/.claude`.
    pub claude: PathBuf,
    /// The file with Claude Code's user-wide MCP servers.
    pub claude_json: PathBuf,
    /// The Claude desktop app's data folders, where its own skills live.
    pub app_data: Vec<PathBuf>,
    pub apps: AppFolders,
    /// The project this process works for.
    pub project: PathBuf,
}

impl Paths {
    pub fn from_env() -> Self {
        let user = env::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let set = |key: &str| env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
        let config = set("CLAUDE_CONFIG_DIR");
        let app_data = match set("ANTIMATTER_APP_DATA") {
            Some(one) => vec![one],
            None => [
                set("LOCALAPPDATA").map(|p| p.join("Claude-Data")),
                set("APPDATA").map(|p| p.join("Claude")),
                Some(user.join("Library/Application Support/Claude")),
                Some(user.join(".config/Claude")),
            ]
            .into_iter()
            .flatten()
            .collect(),
        };
        // The Store edition of the desktop app sees these folders under other names than every other program.
        const STORE: &str = "claude_pzs8sxrjxfjjc";
        let claude_desktop = [
            set("LOCALAPPDATA").map(|p| p.join("Claude-Data").join(STORE)),
            set("LOCALAPPDATA").map(|p| p.join("Packages").join(STORE).join("LocalCache/Roaming/Claude")),
            set("APPDATA").map(|p| p.join("Claude")),
            Some(user.join("Library/Application Support/Claude")),
            Some(user.join(".config/Claude")),
        ];
        let apps = AppFolders {
            claude_desktop: claude_desktop.into_iter().flatten().collect(),
            codex: set("CODEX_HOME").unwrap_or_else(|| user.join(".codex")),
            gemini: set("GEMINI_CLI_HOME").unwrap_or_else(|| user.clone()).join(".gemini"),
            opencode: set("XDG_CONFIG_HOME").unwrap_or_else(|| user.join(".config")).join("opencode"),
        };
        Paths {
            home: set("ANTIMATTER_HOME").unwrap_or_else(|| user.join(".antimatter")),
            claude_json: config.clone().unwrap_or_else(|| user.clone()).join(".claude.json"),
            claude: config.unwrap_or_else(|| user.join(".claude")),
            app_data,
            apps,
            project: set("CLAUDE_PROJECT_DIR").or_else(|| env::current_dir().ok()).unwrap_or_default(),
        }
    }

    pub fn database(&self) -> PathBuf {
        self.home.join("archive.db")
    }

    pub fn transcripts(&self) -> PathBuf {
        self.claude.join("projects")
    }
}

/// The name a project is stored under: the same folder must give the same key however it was typed.
pub fn project_key(path: &Path) -> String {
    key(path, true)
}

/// The same for one folder, also for a scratch workspace, which all share one project.
pub(crate) fn folder_key(path: &Path) -> String {
    key(path, false)
}

fn key(path: &Path, one_scratch: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    let text = path.to_string_lossy();
    let windows = cfg!(windows) || text.as_bytes().get(1) == Some(&b':');
    let rooted = text.starts_with('/') || (windows && text.starts_with('\\'));
    let split = |c: char| c == '/' || (windows && c == '\\');
    for part in text.split(split) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            SCRATCH if one_scratch => return SCRATCH.to_owned(),
            _ if windows => parts.push(part.to_lowercase()),
            _ => parts.push(part.to_owned()),
        }
    }
    let sep = if windows { "\\" } else { "/" };
    format!("{}{}", if rooted { sep } else { "" }, parts.join(sep))
}
