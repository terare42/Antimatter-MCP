// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A map of a project: which file defines what, and what uses what.
//!
//! It is made afresh from the files each time, so it is never out of date and nothing is stored. The
//! definitions are found by their form and the links by name, without a compiler: good for finding the
//! way, no proof that something is unused.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::error::{Result, refused};

const MOST_FILES: usize = 6_000;
const LARGEST_FILE: u64 = 600_000;
const MOST_BYTES: u64 = 200_000_000;
const LONGEST_LINE: usize = 2_000;
/// Folders that hold what others wrote or what a tool made.
const SKIPPED: [&str; 14] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "vendor",
    "venv",
    "env",
    "__pycache__",
    "coverage",
    "bin",
    "obj",
    "Pods",
    "site-packages",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Rust,
    Script,
    Python,
    Go,
    Curly,
    C,
    Ruby,
    Shell,
    Sql,
    Text,
}

fn kind(path: &Path) -> Option<(Kind, &'static str)> {
    Some(match path.extension()?.to_str()?.to_lowercase().as_str() {
        "rs" => (Kind::Rust, "Rust"),
        "js" | "mjs" | "cjs" | "jsx" => (Kind::Script, "JavaScript"),
        "ts" | "tsx" | "mts" | "cts" => (Kind::Script, "TypeScript"),
        "vue" | "svelte" => (Kind::Script, "Vue/Svelte"),
        "py" => (Kind::Python, "Python"),
        "go" => (Kind::Go, "Go"),
        "java" => (Kind::Curly, "Java"),
        "kt" | "kts" => (Kind::Curly, "Kotlin"),
        "cs" => (Kind::Curly, "C#"),
        "swift" => (Kind::Curly, "Swift"),
        "php" => (Kind::Curly, "PHP"),
        "dart" => (Kind::Curly, "Dart"),
        "scala" => (Kind::Curly, "Scala"),
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" => (Kind::C, "C/C++"),
        "rb" => (Kind::Ruby, "Ruby"),
        "sh" | "bash" => (Kind::Shell, "Shell"),
        "sql" => (Kind::Sql, "SQL"),
        "md" => (Kind::Text, "Markdown"),
        _ => return None,
    })
}

/// Every pattern has the kind of the definition in `k`, when the text says it, and its name in `n`.
fn patterns(kind: Kind) -> &'static [Regex] {
    macro_rules! patterns {
        ($($name:ident: $($pattern:literal),+;)+) => {
            $(static $name: LazyLock<Vec<Regex>> =
                LazyLock::new(|| vec![$(Regex::new($pattern).expect("the pattern is part of the program")),+]);)+
        };
    }
    patterns! {
        RUST: r#"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:default|const|async|unsafe|extern(?:\s+"[^"]*")?)\s+)*(?P<k>fn|struct|enum|trait|type|mod|union|macro_rules!)\s+(?P<n>[A-Za-z_]\w*)"#,
              r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?P<k>const|static)\s+(?P<n>[A-Z][A-Z0-9_]+)\s*:";
        SCRIPT: r"^\s*(?:export\s+)?(?:default\s+)?(?:(?:declare|abstract|async)\s+)*(?P<k>function|class|interface|type|enum)\*?\s+(?P<n>[A-Za-z_$][\w$]*)",
                r"^(?:export\s+)?(?P<k>const|let|var)\s+(?P<n>[A-Za-z_$][\w$]*)\s*[=:]",
                r"^\s+(?:(?:public|private|protected|static|async|override|get|set)\s+)*(?P<n>[A-Za-z_$][\w$]*)\s*\([^;]*\)\s*(?::[^{;=]+)?\{\s*$";
        PYTHON: r"^\s*(?:async\s+)?(?P<k>def|class)\s+(?P<n>\w+)", r"^(?P<n>[A-Z][A-Z0-9_]+)\s*(?::[^=]+)?=[^=]";
        GO: r"^(?P<k>func)\s+(?:\([^)]*\)\s*)?(?P<n>\w+)", r"^(?P<k>type)\s+(?P<n>\w+)";
        CURLY: r"^\s*(?:@\w+\s+)*(?:(?:public|private|protected|internal|static|final|abstract|sealed|open|data|override|suspend|inline|async|partial|export|fileprivate|mutating|case)\s+)*(?P<k>class|interface|enum|record|struct|object|trait|protocol|extension|namespace|fun|func|function)\s+(?P<n>\w+)",
               r"^\s*(?:(?:public|private|protected|internal|static|final|abstract|override|virtual|async|synchronized)\s+)+[\w<>\[\],.? ]+\s(?P<n>\w+)\s*\(";
        C: r"^\s*(?:typedef\s+)?(?P<k>class|struct|enum|union|namespace)\s+(?P<n>\w+)\s*(?:[:{].*)?$",
           r"^\s*#\s*(?P<k>define)\s+(?P<n>\w+)",
           r"^[A-Za-z_][\w:<>,\s*&]*[\s*&:](?P<n>~?\w+)\s*\([^;]*$";
        RUBY: r"^\s*(?P<k>def|class|module)\s+(?:self\.)?(?P<n>\w+)";
        SHELL: r"^\s*(?:(?P<k>function)\s+)?(?P<n>[A-Za-z_][\w-]*)\s*\(\)";
        SQL: r"(?i)^\s*create\s+(?:or\s+replace\s+)?(?:unique\s+|virtual\s+|temp\s+|temporary\s+)?(?P<k>table|view|index|function|procedure|trigger)\s+(?:if\s+not\s+exists\s+)?(?:\w+\.)?(?P<n>\w+)";
        TEXT: r"^#{1,3}\s+(?P<n>.{2,80}?)\s*#*$";
    }
    match kind {
        Kind::Rust => &RUST,
        Kind::Script => &SCRIPT,
        Kind::Python => &PYTHON,
        Kind::Go => &GO,
        Kind::Curly => &CURLY,
        Kind::C => &C,
        Kind::Ruby => &RUBY,
        Kind::Shell => &SHELL,
        Kind::Sql => &SQL,
        Kind::Text => &TEXT,
    }
}

/// Words that open a block and look like a method to the pattern.
const NO_NAMES: [&str; 14] = [
    "if", "for", "while", "switch", "catch", "return", "function", "else", "match", "with", "using", "lock", "do",
    "new",
];

#[derive(Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub line: usize,
    file: usize,
    /// The definition around it, such as the class of a method.
    parent: Option<usize>,
}

#[derive(Debug)]
struct Source {
    path: String,
    language: &'static str,
    lines: usize,
}

/// A name in the text: where it stands (`None`: outside every definition) and how it is written.
struct Mention {
    owner: Option<usize>,
    name: String,
    /// It is called, or named through its module.
    call: bool,
    /// It follows a dot, so it may belong to anything.
    dotted: bool,
}

struct Read {
    symbols: Vec<Symbol>,
    mentions: Vec<Mention>,
    lines: usize,
}

pub struct Map {
    pub folder: PathBuf,
    files: Vec<Source>,
    symbols: Vec<Symbol>,
    uses: Vec<Vec<usize>>,
    used_by: Vec<Vec<usize>>,
    /// How often one file names what another defines.
    links: BTreeMap<(usize, usize), usize>,
    /// There were more files than the map takes.
    pub cut: bool,
}

/// A definition with what it uses and what uses it, for people and models to read.
#[derive(Serialize)]
pub struct Described {
    pub name: String,
    pub kind: String,
    pub place: String,
    pub uses: Vec<Place>,
    pub used_by: Vec<Place>,
}

#[derive(Serialize)]
pub struct Place {
    pub name: String,
    pub place: String,
}

#[derive(Serialize)]
pub struct Node {
    pub path: String,
    pub lines: usize,
    /// The files it is linked with.
    pub links: usize,
    pub defines: Vec<Defined>,
}

#[derive(Serialize)]
pub struct Defined {
    pub name: String,
    pub kind: String,
    pub line: usize,
    pub used: usize,
}

/// What the picture is drawn from: the files with the most links.
#[derive(Serialize)]
pub struct Overview {
    pub folder: String,
    pub files: usize,
    pub lines: usize,
    pub definitions: usize,
    pub links: usize,
    pub cut: bool,
    pub languages: Vec<(String, usize)>,
    pub nodes: Vec<Node>,
    /// From, to (places in `nodes`) and how often.
    pub edges: Vec<(usize, usize, usize)>,
}

impl Map {
    pub fn of(folder: &Path) -> Result<Self> {
        let folder = &folder_here(folder)?;
        // Compared without links and other spellings of the same place.
        let real = fs::canonicalize(folder)?;
        let home = std::env::home_dir().and_then(|home| fs::canonicalize(home).ok());
        if real.parent().is_none() || home.is_some_and(|home| home.starts_with(&real)) {
            return Err(refused(
                "map_wide",
                "This folder holds everything of the user; name the folder of one project.",
            ));
        }
        let (mut paths, mut cut) = (Vec::new(), false);
        walk(folder, &mut Vec::new(), &mut paths, &mut 0, &mut cut);
        paths.sort();
        let threads = std::thread::available_parallelism().map_or(2, usize::from).min(8);
        let read: Vec<Option<Read>> = std::thread::scope(|scope| {
            let running: Vec<_> = paths
                .chunks(paths.len().div_ceil(threads).max(1))
                .map(|some| scope.spawn(|| some.iter().map(|p| read(p)).collect::<Vec<_>>()))
                .collect();
            running.into_iter().flat_map(|r| r.join().unwrap_or_default()).collect()
        });
        let mut map = Map {
            folder: folder.to_owned(),
            files: Vec::new(),
            symbols: Vec::new(),
            uses: Vec::new(),
            used_by: Vec::new(),
            links: BTreeMap::new(),
            cut,
        };
        let mut mentions = Vec::new();
        for (path, read) in paths.iter().zip(read) {
            let (Some(read), Some((_, language))) = (read, kind(path)) else { continue };
            let (file, first) = (map.files.len(), map.symbols.len());
            let path = path.strip_prefix(folder).unwrap_or(path).to_string_lossy().replace('\\', "/");
            map.files.push(Source { path, language, lines: read.lines });
            map.symbols.extend(read.symbols.into_iter().map(|s| Symbol {
                file,
                parent: s.parent.map(|p| p + first),
                ..s
            }));
            mentions
                .extend(read.mentions.into_iter().map(|m| (file, Mention { owner: m.owner.map(|o| o + first), ..m })));
        }
        map.link(&mentions);
        Ok(map)
    }

    fn link(&mut self, mentions: &[(usize, Mention)]) {
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (n, symbol) in self.symbols.iter().enumerate().filter(|(_, s)| s.kind != "heading") {
            by_name.entry(&symbol.name).or_default().push(n);
        }
        // What a file names of other files says which of two equal names it means.
        let mut named: HashMap<usize, HashSet<&str>> = HashMap::new();
        for (file, mention) in mentions {
            named.entry(*file).or_default().insert(&mention.name);
        }
        let mut meant = HashMap::new();
        let (mut uses, mut links) = (vec![HashSet::new(); self.symbols.len()], BTreeMap::new());
        for (file, mention) in mentions {
            let Some(all) = by_name.get(mention.name.as_str()) else { continue };
            let common = is_common(&mention.name);
            if common && !mention.call {
                continue;
            }
            // The same name can be there and be named thousands of times.
            let (here, there) = *meant.entry((*file, mention.name.as_str())).or_insert_with(|| {
                let here = all.iter().copied().find(|n| self.symbols[*n].file == *file);
                let there = || {
                    if let [one] = all[..] {
                        return Some(one);
                    }
                    let mut meant = all.iter().copied().filter(|n| {
                        let stem = stem(&self.files[self.symbols[*n].file].path);
                        named.get(file).is_some_and(|names| names.contains(stem))
                    });
                    meant.next().filter(|_| meant.next().is_none())
                };
                (here, here.is_none().then(there).flatten())
            });
            let Some(to) = here.or(there.filter(|_| !(common && mention.dotted))) else { continue };
            if mention.owner == Some(to) {
                continue;
            }
            if let Some(from) = mention.owner {
                uses[from].insert(to);
            }
            if self.symbols[to].file != *file {
                *links.entry((*file, self.symbols[to].file)).or_insert(0) += 1;
            }
        }
        let mut used_by = vec![Vec::new(); self.symbols.len()];
        self.uses = uses
            .into_iter()
            .enumerate()
            .map(|(from, to)| {
                let mut to: Vec<usize> = to.into_iter().collect();
                to.sort_unstable();
                to.iter().for_each(|n| used_by[*n].push(from));
                to
            })
            .collect();
        (self.used_by, self.links) = (used_by, links);
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    fn place(&self, n: usize) -> String {
        let symbol = &self.symbols[n];
        format!("{}:{}", self.files[symbol.file].path, symbol.line)
    }

    /// The name with the definition around it, such as `Store.open`.
    fn full_name(&self, n: usize) -> String {
        let symbol = &self.symbols[n];
        match symbol.parent.map(|p| &self.symbols[p]) {
            Some(parent) if symbol.kind != "heading" && parent.name != symbol.name => {
                format!("{}.{}", parent.name, symbol.name)
            }
            _ => symbol.name.clone(),
        }
    }

    fn described(&self, n: usize) -> Described {
        let places = |all: &[usize]| {
            let mut all = all.to_vec();
            all.sort_by_key(|n| std::cmp::Reverse(self.used_by[*n].len()));
            all.into_iter().map(|n| Place { name: self.full_name(n), place: self.place(n) }).collect()
        };
        Described {
            name: self.full_name(n),
            kind: self.symbols[n].kind.clone(),
            place: self.place(n),
            uses: places(&self.uses[n]),
            used_by: places(&self.used_by[n]),
        }
    }

    /// The definitions the words mean, the closest first.
    fn matching(&self, words: &str) -> Vec<usize> {
        let whole = words.trim().to_lowercase();
        let last = whole.rsplit(['.', ':', '/']).next().unwrap_or_default().trim_end_matches("()").to_owned();
        let parts: Vec<&str> =
            whole.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.chars().count() > 1).collect();
        let mut found: Vec<(usize, usize)> = (0..self.symbols.len())
            .filter_map(|n| {
                let name = self.symbols[n].name.to_lowercase();
                let path = self.files[self.symbols[n].file].path.to_lowercase();
                let exact = if self.full_name(n).to_lowercase() == whole || name == whole {
                    1000
                } else if !last.is_empty() && name == last {
                    500
                } else {
                    0
                };
                let points: usize = parts
                    .iter()
                    .map(|w| {
                        if name == *w {
                            60
                        } else if name.contains(w) {
                            30
                        } else {
                            usize::from(path.contains(w)) * 8
                        }
                    })
                    .sum();
                let points = exact + points;
                (points > 0).then(|| (points * 10 + (self.used_by[n].len() + self.uses[n].len()).min(50), n))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        found.into_iter().map(|(_, n)| n).collect()
    }

    pub fn about(&self, words: &str, limit: usize) -> Vec<Described> {
        self.matching(words).into_iter().take(limit).map(|n| self.described(n)).collect()
    }

    /// The shortest way from one definition to another: each step with how it follows from the one before.
    pub fn way(&self, from: &str, to: &str) -> Result<Option<Vec<(&'static str, Place)>>> {
        let first = |words: &str| {
            self.matching(words)
                .first()
                .copied()
                .ok_or_else(|| refused("map_unknown", format!("The map has nothing called {words}.")))
        };
        let (from, to) = (first(from)?, first(to)?);
        // One direction all the way says something: this ends up in that. Turning round on the way only says that
        // both touch the same thing, so it is the last resort.
        Ok([(true, false), (false, true), (true, true)]
            .into_iter()
            .find_map(|(down, up)| self.shortest(from, to, down, up))
            .map(|steps| {
                let step = |(n, how)| (how, Place { name: self.full_name(n), place: self.place(n) });
                steps.into_iter().map(step).collect()
            }))
    }

    /// Breadth first from one definition to another, along what it uses, what uses it, or both.
    fn shortest(&self, from: usize, to: usize, down: bool, up: bool) -> Option<Vec<(usize, &'static str)>> {
        let mut before: HashMap<usize, (usize, &'static str)> = HashMap::new();
        let mut waiting = VecDeque::from([from]);
        while let Some(n) = waiting.pop_front().filter(|n| *n != to) {
            let uses = self.uses[n].iter().filter(|_| down).map(|m| (*m, "uses"));
            let used_by = self.used_by[n].iter().filter(|_| up).map(|m| (*m, "is used by"));
            let around = self.symbols[n].parent.filter(|_| down && up).map(|m| (m, "is part of"));
            for (m, how) in uses.chain(used_by).chain(around) {
                if m != from && !before.contains_key(&m) {
                    before.insert(m, (n, how));
                    waiting.push_back(m);
                }
            }
        }
        let (mut steps, mut n) = (Vec::new(), to);
        while n != from {
            let (last, how) = *before.get(&n)?;
            steps.push((n, how));
            n = last;
        }
        steps.push((from, ""));
        steps.reverse();
        Some(steps)
    }

    /// The definitions used from the most places.
    pub fn central(&self, limit: usize) -> Vec<(Place, usize)> {
        let mut all: Vec<usize> = (0..self.symbols.len()).filter(|n| !self.used_by[*n].is_empty()).collect();
        all.sort_by_key(|n| std::cmp::Reverse(self.used_by[*n].len()));
        all.truncate(limit);
        all.into_iter()
            .map(|n| (Place { name: self.full_name(n), place: self.place(n) }, self.used_by[n].len()))
            .collect()
    }

    pub fn overview(&self, limit: usize) -> Overview {
        let mut near: Vec<HashSet<usize>> = vec![HashSet::new(); self.files.len()];
        for (a, b) in self.links.keys() {
            near[*a].insert(*b);
            near[*b].insert(*a);
        }
        let mut order: Vec<usize> = (0..self.files.len()).collect();
        order.sort_by_key(|f| (std::cmp::Reverse(near[*f].len()), std::cmp::Reverse(self.files[*f].lines)));
        order.truncate(limit);
        let place: HashMap<usize, usize> = order.iter().enumerate().map(|(at, file)| (*file, at)).collect();
        let mut defines: HashMap<usize, Vec<Defined>> = HashMap::new();
        for (n, symbol) in self.symbols.iter().enumerate().filter(|(_, s)| place.contains_key(&s.file)) {
            defines.entry(symbol.file).or_default().push(Defined {
                name: self.full_name(n),
                kind: symbol.kind.clone(),
                line: symbol.line,
                used: self.used_by[n].len(),
            });
        }
        let mut languages: BTreeMap<&str, usize> = BTreeMap::new();
        self.files.iter().for_each(|f| *languages.entry(f.language).or_default() += 1);
        let mut languages: Vec<(String, usize)> = languages.into_iter().map(|(l, n)| (l.to_owned(), n)).collect();
        languages.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        Overview {
            folder: self.folder.display().to_string(),
            files: self.files.len(),
            lines: self.files.iter().map(|f| f.lines).sum(),
            definitions: self.symbols.len(),
            links: self.uses.iter().map(Vec::len).sum(),
            cut: self.cut,
            languages,
            edges: self.links.iter().filter_map(|((a, b), n)| Some((*place.get(a)?, *place.get(b)?, *n))).collect(),
            nodes: order
                .iter()
                .map(|f| {
                    let mut defines = defines.remove(f).unwrap_or_default();
                    defines.sort_by_key(|d| std::cmp::Reverse(d.used));
                    defines.truncate(12);
                    let Source { path, lines, .. } = &self.files[*f];
                    Node { path: path.clone(), lines: *lines, links: near[*f].len(), defines }
                })
                .collect(),
        }
    }
}

fn stem(path: &str) -> &str {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default().split('.').next().unwrap_or_default();
    // These are named after their folder.
    if ["mod", "index", "__init__", "lib", "main"].contains(&name) { parts.next().unwrap_or(name) } else { name }
}

/// One lower-case word is as likely a variable as the function of that name.
fn is_common(name: &str) -> bool {
    name.chars().all(|c| c.is_lowercase())
}

/// The whole path of a file or folder. A path to another computer is refused before anything looks at it:
/// Windows would sign in there by itself, and whoever runs that computer would get the user's login.
pub fn on_this_computer(path: &Path) -> Result<PathBuf> {
    let no = || refused("elsewhere", format!("{} is not on this computer.", path.display()));
    let full = std::path::absolute(path).map_err(|_| no())?;
    if let Some(Component::Prefix(prefix)) = full.components().next()
        && !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    {
        return Err(no());
    }
    Ok(full)
}

fn folder_here(folder: &Path) -> Result<PathBuf> {
    let full = on_this_computer(folder)?;
    if !full.is_dir() {
        return Err(refused("map_folder", format!("{} is not a folder on this computer.", folder.display())));
    }
    Ok(full)
}

/// The lines of a `.gitignore` that name a file or folder plainly, or all files with one ending.
fn ignored(folder: &Path) -> Vec<String> {
    let file = folder.join(".gitignore");
    // The project may be a stranger's: a link could lead anywhere, even to another computer.
    let fits = fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= 64_000);
    let text = if fits { fs::read_to_string(file).unwrap_or_default() } else { String::new() };
    text.lines()
        .map(|l| l.trim().trim_matches('/'))
        .filter(|l| !l.is_empty() && !l.starts_with(['#', '!']) && !l.trim_start_matches('*').contains(['*', '/', '[']))
        .map(str::to_owned)
        .collect()
}

fn walk(folder: &Path, rules: &mut Vec<String>, paths: &mut Vec<PathBuf>, bytes: &mut u64, cut: &mut bool) {
    let before = rules.len();
    rules.extend(ignored(folder));
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // A link may lead out of the project or in a circle.
        let Ok(kind_of) = entry.file_type() else { continue };
        let skipped = name.starts_with('.')
            || rules.iter().any(|rule| match rule.strip_prefix('*') {
                Some(ending) => name.ends_with(ending),
                None => name == *rule,
            });
        if skipped {
            continue;
        }
        if kind_of.is_dir() {
            if !SKIPPED.contains(&name.as_str()) {
                folders.push(entry.path());
            }
        } else if kind_of.is_file()
            && kind(&entry.path()).is_some()
            && !name.contains(".min.")
            && let Some(size) = entry.metadata().ok().map(|m| m.len()).filter(|size| *size <= LARGEST_FILE)
        {
            *bytes += size;
            if paths.len() == MOST_FILES || *bytes > MOST_BYTES {
                *cut = true;
                break;
            }
            paths.push(entry.path());
        }
    }
    folders.sort();
    for folder in folders {
        if !*cut {
            walk(&folder, rules, paths, bytes, cut);
        }
    }
    rules.truncate(before);
}

fn read(path: &Path) -> Option<Read> {
    let text = String::from_utf8(fs::read(path).ok()?).ok()?;
    Some(parse(&text, kind(path)?.0))
}

fn parse(text: &str, kind: Kind) -> Read {
    let (mut symbols, mut mentions) = (Vec::<Symbol>::new(), Vec::new());
    // The definitions the line stands in, with how far each is indented.
    let mut inside: Vec<(usize, usize)> = Vec::new();
    let (mut lines, mut fenced, mut comment) = (0, false, false);
    for (n, line) in text.lines().enumerate() {
        lines = n + 1;
        let start = line.trim_start();
        if start.is_empty() {
            continue;
        }
        if kind == Kind::Text {
            fenced ^= start.starts_with("```");
            if fenced || start.starts_with("```") {
                continue;
            }
        } else if !matches!(kind, Kind::Python | Kind::Ruby | Kind::Shell) {
            let opens = start.starts_with("/*");
            let was = comment;
            comment = (was || opens) && !line.contains("*/");
            if was || opens {
                continue;
            }
        }
        if line.len() > LONGEST_LINE {
            continue;
        }
        let code = without_comment(line, kind);
        if code.trim().is_empty() {
            continue;
        }
        let depth = line.len() - start.len();
        let found = patterns(kind).iter().find_map(|p| p.captures(code)).and_then(|c| {
            let name = c.name("n")?.as_str();
            let known = kind != Kind::Text && (NO_NAMES.contains(&name) || name == "_");
            (!known).then(|| (name.to_owned(), c.name("k").map_or("", |k| k.as_str()).to_owned()))
        });
        if kind == Kind::Text {
            if found.is_some() {
                inside.clear();
            }
        } else if !start.starts_with(['}', ')', ']', '{']) {
            while inside.last().is_some_and(|(_, d)| *d >= depth) {
                inside.pop();
            }
        }
        if let Some((name, word)) = found {
            let kind = match (kind, word.as_str()) {
                (Kind::Text, _) => "heading",
                (Kind::Python, "") => "const",
                (_, "" | "fn" | "def" | "func" | "fun") => "function",
                (_, "macro_rules!" | "define") => "macro",
                (_, "mod") => "module",
                (_, other) => other,
            };
            symbols.push(Symbol {
                name,
                kind: kind.to_lowercase(),
                line: n + 1,
                file: 0,
                parent: inside.last().map(|(s, _)| *s),
            });
            inside.push((symbols.len() - 1, depth));
        }
        mention(code, kind, inside.last().map(|(s, _)| *s), &mut mentions);
    }
    Read { symbols, mentions, lines }
}

fn without_comment(line: &str, kind: Kind) -> &str {
    let mark = match kind {
        Kind::Text => return line,
        Kind::Python | Kind::Ruby | Kind::Shell => "#",
        Kind::Sql => "--",
        _ => "//",
    };
    let (mut quotes, mut counted) = (0, 0);
    for (at, _) in line.match_indices(mark) {
        // An address or a mark inside quotes begins no comment.
        quotes += line[counted..at].bytes().filter(|b| *b == b'"' || *b == b'\'').count();
        counted = at;
        if quotes % 2 == 0 && !line[..at].ends_with(':') {
            return &line[..at];
        }
    }
    line
}

fn mention(code: &str, kind: Kind, owner: Option<usize>, into: &mut Vec<Mention>) {
    let mut add = |code: &str| {
        let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let mut at = 0;
        while let Some(start) = code[at..].find(is_part).map(|n| n + at) {
            let end = code[start..].find(|c| !is_part(c)).map_or(code.len(), |n| n + start);
            let name = &code[start..end];
            at = end;
            if name.chars().count() < 3 || name.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let (left, right) = (&code[..start], &code[end..]);
            into.push(Mention {
                owner,
                name: name.to_owned(),
                call: right.starts_with(['(', '!', '`']) || right.starts_with("::") || left.ends_with("::"),
                dotted: left.ends_with('.'),
            });
        }
    };
    if kind == Kind::Text {
        // In prose only what is set as code means a definition.
        for piece in code.split('`').skip(1).step_by(2) {
            add(piece);
        }
    } else {
        add(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, Map) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let map = Map::of(root.path()).unwrap();
        (root, map)
    }

    fn names(all: &[Place]) -> Vec<&str> {
        all.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn links_definitions_across_files_and_languages() {
        let (_root, map) = project(&[
            (
                "src/store.rs",
                "pub struct Store;\n\nimpl Store {\n    pub fn open_archive() -> Store {\n        read_header()\n    }\n}\n\nfn read_header() -> Store {\n    Store\n}\n",
            ),
            (
                "src/main.rs",
                "// open_archive in a comment is no use\nfn main() {\n    let s = Store::open_archive();\n}\n",
            ),
            (
                "web/app.py",
                "class Page:\n    def draw_page(self):\n        return load_rows()\n\ndef load_rows():\n    return []\n\nPage().draw_page()\n",
            ),
            ("README.md", "# Start\n\nCall `open_archive` first.\n"),
        ]);
        let open = &map.about("open_archive", 1)[0];
        assert_eq!((open.kind.as_str(), open.place.as_str()), ("function", "src/store.rs:4"));
        assert_eq!(names(&open.uses), ["Store", "read_header"]);
        assert_eq!(names(&open.used_by), ["Start", "main"]);
        let draw = &map.about("Page.draw_page", 1)[0];
        assert_eq!((draw.name.as_str(), names(&draw.uses)), ("Page.draw_page", vec!["load_rows"]));
        let way = map.way("main", "read_header").unwrap().unwrap();
        assert_eq!(
            way.iter().map(|(how, p)| (*how, p.name.as_str())).collect::<Vec<_>>(),
            [("", "main"), ("uses", "open_archive"), ("uses", "read_header")]
        );
        assert!(map.way("main", "load_rows").unwrap().is_none());
        assert!(map.way("main", "nothing_here").is_err());
        let view = map.overview(10);
        assert_eq!((view.files, view.nodes[0].path.as_str()), (4, "src/store.rs"));
        assert_eq!(view.edges.len(), 2);
    }

    #[test]
    fn equal_names_are_told_apart_or_left_out() {
        let (_root, map) = project(&[
            ("a.js", "export function render_all() {\n}\n"),
            ("b.js", "export function render_all() {\n}\n"),
            ("one.js", "import { render_all } from './a.js';\nfunction first() {\n  render_all();\n}\n"),
            ("abc.js", "function second() {\n  render_all();\n  list.push(1);\n}\n"),
            ("push.js", "function push() {\n}\n"),
        ]);
        assert!(map.about("first", 1)[0].uses.is_empty(), "a name of one letter says too little");
        assert!(map.about("second", 1)[0].uses.is_empty());
    }

    #[test]
    fn leaves_out_what_is_ignored_hidden_or_made_by_tools() {
        let (_root, map) = project(&[
            (".gitignore", "secret\n*.gen.js\n# note\n"),
            ("secret/x.js", "function hidden_one() {\n}\n"),
            ("a.gen.js", "function hidden_two() {\n}\n"),
            ("node_modules/y.js", "function hidden_three() {\n}\n"),
            (".cache/z.js", "function hidden_four() {\n}\n"),
            ("ok.js", "function seen() {\n}\n"),
        ]);
        assert_eq!(map.overview(10).definitions, 1);
        assert!(Map::of(Path::new("/")).is_err());
        let home = std::env::home_dir().unwrap();
        assert!(Map::of(&home).is_err() && Map::of(home.parent().unwrap()).is_err());
        assert!(Map::of(&home.join("..").join(home.file_name().unwrap())).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn a_path_to_another_computer_is_refused_unseen() {
        for path in [
            r"\\127.0.0.1\share",
            "//127.0.0.1/share",
            r"\\?\UNC\127.0.0.1\share",
            r"\\.\UNC\127.0.0.1\share",
            r"\\.\pipe\x",
        ] {
            assert!(on_this_computer(Path::new(path)).unwrap_err().to_string().contains("on this computer"), "{path}");
            let full = std::path::absolute(path).unwrap();
            let Some(Component::Prefix(prefix)) = full.components().next() else { panic!("{path}") };
            assert!(!matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)), "{path}");
        }
    }

    #[test]
    fn a_folder_made_to_be_slow_is_soon_done() {
        let start = std::time::Instant::now();
        let same = "fn abc() {}\n".repeat(40_000);
        let calls = "fn other() { abc() }\n".repeat(20_000);
        project(&[("a.rs", &same), ("b.rs", &same), ("c.rs", &calls), ("d.rs", &calls)]);
        let marks = format!("\"{}\n", "/".repeat(LONGEST_LINE - 2)).repeat(250);
        let files: Vec<(String, &str)> = (0..4).map(|n| (format!("{n}.rs"), marks.as_str())).collect();
        project(&files.iter().map(|(name, text)| (name.as_str(), *text)).collect::<Vec<_>>());
        assert!(start.elapsed() < std::time::Duration::from_secs(30));
    }

    #[test]
    fn odd_texts_do_no_harm() {
        for text in
            ["", "\u{feff}fn", "é\u{301}(", "'\"//\"'", "```\n# no\n", "fn ç_é() { ğ::ş() }", "/* \n*/ fn a() {}"]
        {
            for kind in [Kind::Rust, Kind::Script, Kind::C, Kind::Text, Kind::Curly, Kind::Sql, Kind::Shell] {
                parse(text, kind);
            }
        }
    }
}
