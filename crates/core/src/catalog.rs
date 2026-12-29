// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The user's skills, agents, commands, rules, MCP servers and plugins, whether switched on or off.
//!
//! Of servers only the name and the kind are kept: their commands and addresses can carry keys.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value as Json;

use crate::error::{Result, refused};
use crate::ingest::{stable_hash, walk};
use crate::paths::{Paths, project_key};
use crate::search::loose;
use crate::shelf::Shelf;
use crate::shield::SHAPES;
use crate::spelling::{Words, forgiven, near};
use crate::store::Store;
use crate::text::{fold, one_line, re, redact, terms};

pub const KINDS: [&str; 13] = [
    "skill",
    "agent",
    "mcp",
    "connector",
    "command",
    "rule",
    "plugin",
    "plugin-skill",
    "plugin-agent",
    "plugin-command",
    "plugin-mcp",
    "app-skill",
    "added-skill",
];
/// No skill or agent file is this long; anything longer is not meant to be read as one.
const LONGEST: u64 = 2_000_000;
/// How much a query word in the name outweighs one in the text.
const NAME_BONUS: f64 = 8.0;

static HEADER: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)^\s*---[ \t]*\r?\n(.*?)\n---"));
static NAME: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^name:[ \t]*(.+)$"));
static ABOUT: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^description:[ \t]*(.+(?:\n[ \t]+.+)*)"));
static CONNECTOR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^\|\s*([^|`]+?)\s*\|\s*`([0-9a-f]{8}-[0-9a-f-]{27})`\s*\|"));

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub off: bool,
    pub about: String,
}

enum Source {
    File(PathBuf),
    /// Name and description of something that has no file of its own.
    Listed(String, String),
}

struct Found {
    kind: &'static str,
    stamp: i64,
    source: Source,
}

/// Reads a settings file. A missing or broken one counts as empty, so that one plugin's typo
/// does not hide everything else.
fn read_json(path: &Path) -> Json {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Json::Null)
}

fn entries(value: &Json) -> impl Iterator<Item = (&String, &Json)> {
    value.as_object().into_iter().flatten()
}

fn list(value: &Json) -> impl Iterator<Item = &Json> {
    value.as_array().into_iter().flatten()
}

fn servers(conf: &Json) -> impl Iterator<Item = (&String, &str)> {
    let inner = conf.get("mcpServers").unwrap_or(conf);
    entries(inner).filter_map(|(name, one)| {
        let local = one.get("command").is_some();
        (local || one.get("url").is_some())
            .then(|| (name, one["type"].as_str().unwrap_or(if local { "stdio" } else { "http" })))
    })
}

/// Name and folder of every installed plugin.
fn plugins(claude: &Path) -> Vec<(String, Vec<PathBuf>)> {
    let conf = read_json(&claude.join("plugins/installed_plugins.json"));
    entries(&conf["plugins"])
        .map(|(name, installs)| {
            let roots = list(installs).filter_map(|i| i["installPath"].as_str()).map(PathBuf::from);
            (name.clone(), roots.filter(|p| p.is_absolute()).collect())
        })
        .collect()
}

fn is_skill(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "SKILL.md")
}

fn is_page(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "md")
}

fn stamp_of(value: &impl Hash) -> i64 {
    let mut all = Bytes(Vec::new());
    value.hash(&mut all);
    stable_hash(&all.0)
}

/// Collects what a value hashes.
struct Bytes(Vec<u8>);

impl Hasher for Bytes {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn finish(&self) -> u64 {
        stable_hash(&self.0) as u64
    }
}

#[derive(Default)]
struct Finds(HashMap<String, Found>);

impl Finds {
    fn files(&mut self, kind: &'static str, dir: &Path, depth: usize, wanted: impl Fn(&Path) -> bool) {
        walk(dir, depth, &mut |path, _| {
            if !wanted(&path) {
                return;
            }
            let Ok(meta) = fs::metadata(&path) else {
                return;
            };
            if !meta.is_file() || meta.len() > LONGEST {
                return;
            }
            let changed = meta.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
            let stamp = stamp_of(&(SHAPES, changed.map(|d| d.as_nanos()), meta.len()));
            // The same file can be reached twice; the first, more exact kind stays.
            self.0.entry(path.to_string_lossy().into_owned()).or_insert(Found {
                kind,
                stamp,
                source: Source::File(path),
            });
        });
    }

    fn listed(&mut self, key: String, kind: &'static str, name: &str, about: String) {
        let stamp = stamp_of(&(SHAPES, name, &about));
        self.0.insert(key, Found { kind, stamp, source: Source::Listed(name.to_owned(), about) });
    }
}

/// Whether `path` lies in `skills/<name>/` below one of the desktop app's plugin folders.
fn is_app_skill(root: &Path, path: &Path) -> bool {
    let parts: Vec<_> = path.strip_prefix(root).into_iter().flat_map(Path::components).collect();
    let is = |i: usize, name: &str| matches!(parts.get(i), Some(Component::Normal(n)) if *n == name);
    let below = |start: usize| parts.len() == start + 3 && is(start, "skills") && is_skill(path);
    let plugin = parts.get(4).is_some_and(|c| c.as_os_str().to_string_lossy().starts_with("plugin_"));
    (is(1, "local-agent-mode-sessions") && is(2, "skills-plugin") && below(5)) || (is(1, "rpm") && plugin && below(5))
}

/// The name a file gives itself, or else the one its place gives it.
pub fn name_of(kind: &str, path: &Path, text: &str) -> String {
    let given =
        HEADER.captures(text).and_then(|h| NAME.captures(h.get(1)?.as_str())?.get(1).map(|m| m.as_str().to_owned()));
    if let Some(name) = given {
        return name.trim().trim_matches(['"', '\'']).to_owned();
    }
    let from = if kind.ends_with("skill") { path.parent().and_then(Path::file_name) } else { path.file_stem() };
    from.unwrap_or_default().to_string_lossy().into_owned()
}

fn about_of(text: &str) -> String {
    let header = HEADER.captures(text).and_then(|h| h.get(1)).map_or("", |m| m.as_str());
    let about = match ABOUT.captures(header) {
        Some(m) => one_line(&m[1]),
        None => one_line(crate::text::head(&HEADER.replace(text, ""), 600)),
    };
    crate::text::head(about.trim_matches(['"', '\'']), 220).to_owned()
}

/// What the user's settings switch off. Read afresh each time, because it changes outside Antimatter.
struct Off {
    skills: HashSet<String>,
    servers: HashSet<String>,
    agents: HashSet<String>,
    enabled: HashSet<String>,
    closed_roots: Vec<PathBuf>,
    /// Skills from the shelf that a session uses right now.
    in_use: HashSet<String>,
}

impl Off {
    fn read(paths: &Paths) -> Self {
        let claude = &paths.claude;
        let conf = read_json(&claude.join("settings.json"));
        let enabled: HashSet<String> = entries(&conf["enabledPlugins"])
            .filter(|(_, v)| **v != false && !v.is_null())
            .map(|(k, _)| k.clone())
            .collect();
        Off {
            skills: entries(&conf["skillOverrides"]).filter(|(_, v)| *v == "off").map(|(k, _)| k.clone()).collect(),
            servers: list(&conf["deniedMcpServers"])
                .filter_map(|d| d["serverName"].as_str().map(str::to_owned))
                .collect(),
            agents: list(&conf["permissions"]["deny"])
                .filter_map(|d| Some(d.as_str()?.strip_prefix("Agent(")?.strip_suffix(')')?.replace('\\', "")))
                .collect(),
            closed_roots: plugins(claude)
                .into_iter()
                .filter(|(name, _)| !enabled.contains(name))
                .flat_map(|(_, roots)| roots)
                .collect(),
            enabled,
            in_use: Shelf::new(&paths.home).all().into_iter().filter(|s| s.is_on()).map(|s| s.slug).collect(),
        }
    }

    fn is(&self, kind: &str, name: &str, key: &str) -> bool {
        let folder = || Path::new(key).parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        match kind {
            "skill" => self.skills.contains(name) || self.skills.contains(folder().as_ref()),
            "added-skill" => !self.in_use.contains(folder().as_ref()),
            "agent" => self.agents.contains(name),
            "mcp" => self.servers.contains(name),
            "connector" => true, // only closed ones are ever listed
            "plugin" => !self.enabled.contains(name),
            _ => kind.starts_with("plugin-") && self.closed_roots.iter().any(|r| Path::new(key).starts_with(r)),
        }
    }
}

impl Store {
    /// Two Claude Code folders can share one archive; each sees only its own catalog.
    fn scope(&self) -> String {
        project_key(&self.paths.claude)
    }

    fn look_around(&self) -> Result<HashMap<String, Found>> {
        let claude = &self.paths.claude;
        let mut finds = Finds::default();
        finds.files("skill", &claude.join("skills"), 6, is_skill);
        finds.files("agent", &claude.join("agents"), 6, is_page);
        finds.files("command", &claude.join("commands"), 6, is_page);
        finds.files("rule", claude, 0, is_page);
        // Kept apart from the user's own skills; a skill may hold further ones, which are not listed.
        finds.files("added-skill", &Shelf::new(&self.paths.home).folder(), 1, is_skill);
        let user = read_json(&self.paths.claude_json);
        for (name, kind) in servers(&user["mcpServers"]) {
            finds.listed(format!("mcp:{name}"), "mcp", name, format!("MCP server ({kind})"));
        }
        for (project, conf) in entries(&user["projects"]) {
            for (name, kind) in servers(&conf["mcpServers"]) {
                finds.listed(
                    format!("mcp:{project}:{name}"),
                    "mcp",
                    name,
                    format!("MCP server ({kind}) of project {project}"),
                );
            }
        }
        for (plugin, roots) in plugins(claude) {
            finds.listed(
                format!("plugin:{plugin}"),
                "plugin",
                &plugin,
                format!("Plugin. Turn on: claude plugin enable {plugin}"),
            );
            for root in roots {
                finds.files("plugin-command", &root.join("commands"), 6, is_page);
                finds.files("plugin-agent", &root.join("agents"), 0, is_page);
                let before = finds.0.len();
                finds.files("plugin-skill", &root.join("skills"), 1, is_skill);
                if finds.0.len() == before {
                    finds.files("plugin-skill", &root, 6, is_skill);
                }
                let own = read_json(&root.join(".claude-plugin/plugin.json"));
                let inline = if own["mcpServers"].is_object() { &own["mcpServers"] } else { &Json::Null };
                for conf in [&read_json(&root.join(".mcp.json")), inline] {
                    for (name, kind) in servers(conf) {
                        let key = root.join(format!("mcp:{name}")).to_string_lossy().into_owned();
                        finds.listed(key, "plugin-mcp", name, format!("MCP server ({kind}) of plugin {plugin}"));
                    }
                }
            }
        }
        for root in &self.paths.app_data {
            // Only the two places the app keeps skills in; the rest of its folder can be very large.
            for account in fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()) {
                for place in ["local-agent-mode-sessions/skills-plugin", "rpm"] {
                    finds.files("app-skill", &account.join(place), 5, |p| is_app_skill(root, p));
                }
            }
        }
        // Closed account connectors are on no disk. A user can keep a list of them and name it in the settings.
        if let Some(file) = self.setting("closed_connectors_file")? {
            let text = fs::read_to_string(file).unwrap_or_default();
            for m in CONNECTOR.captures_iter(&text) {
                finds.listed(
                    format!("connector:{}", &m[2]),
                    "connector",
                    &m[1],
                    format!("claude.ai connector {}", &m[2]),
                );
            }
        }
        Ok(finds.0)
    }

    /// Brings the catalog in line with what is installed now.
    pub fn sync_catalog(&self) -> Result<()> {
        let scope = self.scope();
        let own = |key: &str| format!("{scope}\n{key}");
        let mut known: HashMap<String, i64> = HashMap::new();
        for row in self
            .db
            .prepare_cached("SELECT key, stamp FROM catalog WHERE scope=?")?
            .query_map([&scope], |r| Ok((r.get(0)?, r.get(1)?)))?
        {
            let (key, stamp) = row?;
            known.insert(key, stamp);
        }
        let mut fresh = Vec::new();
        for (key, found) in self.look_around()? {
            if known.remove(&own(&key)) == Some(found.stamp) {
                continue;
            }
            // An unreadable file is left out, and tried again next time.
            let (name, about, text) = match found.source {
                Source::Listed(name, about) => {
                    let about = redact(&about);
                    (name, about.clone(), about)
                }
                Source::File(path) => {
                    let Ok(raw) = fs::read(&path) else { continue };
                    let text = redact(&String::from_utf8_lossy(&raw));
                    (name_of(found.kind, &path, &text), about_of(&text), format!("File: {}\n\n{text}", path.display()))
                }
            };
            fresh.push((own(&key), found.stamp, found.kind, name, about, text));
        }
        if fresh.is_empty() && known.is_empty() {
            return Ok(());
        }
        self.write(|tx| {
            for key in known.keys().chain(fresh.iter().map(|f| &f.0)) {
                remove(tx, key)?;
            }
            for (key, stamp, kind, name, about, text) in &fresh {
                tx.prepare_cached(
                    "INSERT INTO catalog(key, scope, stamp, kind, name, about, text) VALUES(?,?,?,?,?,?,?)",
                )?
                .execute(params![key, scope, stamp, kind, name, about, text])?;
                tx.prepare_cached("INSERT INTO catalog_fts(rowid, name, body) VALUES(?,?,?)")?.execute(params![
                    tx.last_insert_rowid(),
                    fold(name),
                    fold(text)
                ])?;
            }
            Ok(())
        })
    }

    /// Catalog entries: the best matches first, or all of them by name when `query` has no words.
    pub fn catalog(&self, query: &str, kind: Option<&str>) -> Result<Vec<Entry>> {
        if let Some(k) = kind.filter(|k| !KINDS.contains(k)) {
            return Err(refused("unknown_kind", format!("Unknown kind: {k}. One of: {}", KINDS.join(", "))));
        }
        let (off, scope, mut words) = (Off::read(&self.paths), self.scope(), terms(query, 16));
        let read = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(f64, Entry)> {
            let (key, kind, name): (String, String, String) = (r.get(1)?, r.get(2)?, r.get(3)?);
            let own = key.split_once('\n').map_or("", |(_, k)| k);
            let off = off.is(&kind, &name, own);
            Ok((r.get(5)?, Entry { id: r.get(0)?, kind, name, off, about: r.get(4)? }))
        };
        const COLUMNS: &str = "c.id, c.key, c.kind, c.name, c.about";
        if words.is_empty() {
            let sql = format!("SELECT {COLUMNS}, 0.0 FROM catalog c WHERE scope=?1 AND (?2 IS NULL OR kind=?2)");
            let rows = self
                .db
                .prepare_cached(&sql)?
                .query_map(params![scope, kind], read)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut all: Vec<(String, Entry)> = rows.into_iter().map(|(_, e)| (fold(&e.name), e)).collect();
            all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
            return Ok(all.into_iter().map(|(_, e)| e).collect());
        }
        self.add_spellings(&mut words)?;
        let sql = format!(
            "SELECT {COLUMNS}, bm25(catalog_fts) FROM catalog_fts JOIN catalog c ON c.id=catalog_fts.rowid
             WHERE catalog_fts MATCH ?3 AND scope=?1 AND (?2 IS NULL OR kind=?2)"
        );
        let mut rows = self
            .db
            .prepare_cached(&sql)?
            .query_map(params![scope, kind, loose(&words)], read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (score, entry) in &mut rows {
            let name = fold(&entry.name);
            *score -= NAME_BONUS * words.iter().filter(|w| name.contains(w.as_str())).count() as f64;
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
        Ok(rows.into_iter().map(|(_, e)| e).collect())
    }

    /// Adds what may have been meant by words that no entry has.
    fn add_spellings(&self, words: &mut Vec<String>) -> Result<()> {
        let until = Instant::now() + Duration::from_millis(200);
        let mut known = self.db.prepare_cached("SELECT EXISTS(SELECT 1 FROM catalog_fts WHERE catalog_fts MATCH ?)")?;
        let mut more = Vec::new();
        for word in words.iter().filter(|w| forgiven(w) > 0) {
            if known.query_row([format!("\"{word}\"*")], |r| r.get(0))? {
                continue;
            }
            let mut found = near(&self.db, Words::Index("catalog_fts"), word, forgiven(word), true, until)?;
            found.sort_unstable();
            let nearest = found.first().map(|f| f.0);
            more.extend(found.into_iter().filter(|f| Some(f.0) == nearest).map(|f| f.1).take(3));
        }
        words.append(&mut more);
        Ok(())
    }

    /// An entry with its whole text.
    pub fn catalog_entry(&self, id: i64) -> Result<(Entry, String)> {
        let found = self
            .db
            .prepare_cached("SELECT key, kind, name, about, text FROM catalog WHERE id=? AND scope=?")?
            .query_row(params![id, self.scope()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Entry { id, kind: r.get(1)?, name: r.get(2)?, off: false, about: r.get(3)? },
                    r.get(4)?,
                ))
            })
            .optional()?;
        let Some((key, mut entry, text)) = found else {
            return Err(refused("no_entry", format!("No catalog entry {id}. Look it up again with context_catalog.")));
        };
        entry.off = Off::read(&self.paths).is(&entry.kind, &entry.name, key.split_once('\n').map_or("", |(_, k)| k));
        Ok((entry, text))
    }

    pub fn catalog_counts(&self) -> Result<BTreeMap<String, i64>> {
        let mut query = self.db.prepare_cached("SELECT kind, count(*) FROM catalog WHERE scope=? GROUP BY kind")?;
        Ok(query.query_map([self.scope()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }
}

fn remove(tx: &Connection, key: &str) -> Result<()> {
    let id: Option<i64> =
        tx.prepare_cached("SELECT id FROM catalog WHERE key=?")?.query_row([key], |r| r.get(0)).optional()?;
    if let Some(id) = id {
        tx.prepare_cached("DELETE FROM catalog_fts WHERE rowid=?")?.execute([id])?;
        tx.prepare_cached("DELETE FROM catalog WHERE id=?")?.execute([id])?;
    }
    Ok(())
}
