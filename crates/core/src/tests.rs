// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The whole core at work on a temporary folder.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;

use crate::error::Error;
use crate::paths::Paths;
use crate::search::Query;
use crate::store::{GENERAL, Role, Store};
use crate::trash::Scope;

const CHAT: &str = "11111111-2222-3333-4444-555555555555";

struct World {
    dir: TempDir,
    store: Store,
}

fn paths(dir: &TempDir) -> Paths {
    let root = dir.path();
    Paths {
        home: root.join("home"),
        claude: root.join("claude"),
        claude_json: root.join("claude.json"),
        app_data: vec![root.join("app")],
        apps: crate::paths::AppFolders::default(),
        project: root.join("work"),
    }
}

impl World {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("claude/projects/p")).unwrap();
        fs::create_dir_all(dir.path().join("work")).unwrap();
        let store = Store::open(paths(&dir), Duration::from_secs(5)).unwrap();
        World { dir, store }
    }

    fn file(&self, path: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn line(&self, uuid: &str, kind: &str, text: &str) -> String {
        json!({"type": kind, "uuid": uuid, "sessionId": CHAT, "cwd": self.dir.path().join("work"),
            "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": kind, "content": text}})
        .to_string()
            + "\n"
    }

    fn say(&self, uuid: &str, kind: &str, text: &str) {
        self.raw(&self.line(uuid, kind, text));
    }

    /// Adds finished lines to the transcript as they are.
    fn raw(&self, lines: &str) {
        let path = self.dir.path().join(format!("claude/projects/p/{CHAT}.jsonl"));
        let mut file = OpenOptions::new().create(true).append(true).open(path).unwrap();
        file.write_all(lines.as_bytes()).unwrap();
    }

    fn sync(&self) {
        assert!(self.store.sync(Some(Duration::from_secs(20))).unwrap());
    }

    fn find(&self, text: &str) -> Vec<String> {
        let query = Query { text: text.into(), limit: 30, ..Query::default() };
        self.store.search(&query).unwrap().hits.into_iter().map(|h| h.text).collect()
    }
}

fn code<T>(result: crate::error::Result<T>) -> &'static str {
    match result {
        Err(Error::Refused { code, .. }) => code,
        Err(e) => panic!("{e}"),
        Ok(_) => "accepted",
    }
}

#[test]
fn a_misspelled_word_finds_what_was_meant() {
    let w = World::new();
    w.say("a", "user", "The walrus sleeps on the ice.");
    w.say("b", "user", "Veritabanındaki kayıtlar silinmesin.");
    w.say("c", "user", "Nothing of interest here.");
    w.sync();
    let search = |text: &str| w.store.search(&Query { text: text.into(), limit: 9, ..Query::default() }).unwrap();
    for (typed, meant) in [("wlarus", "walrus"), ("qalrus", "walrus"), ("vertiabanı", "veritabani")] {
        let found = search(typed);
        assert_eq!(found.hits.len(), 1, "{typed}");
        assert_eq!(found.spellings[0].meant, meant, "{typed}");
        assert!(found.words.iter().any(|t| t == meant));
    }
    // A word that is there is taken as meant, and nonsense finds nothing.
    assert!(search("walrus").spellings.is_empty());
    assert!(search("xqzvkpwt").hits.is_empty());
    // Words of deleted messages are not offered.
    w.store.forget_session(CHAT).unwrap();
    let found = search("wlarus");
    assert!(found.hits.is_empty() && found.spellings.is_empty());
}

#[test]
fn a_word_finds_others_that_mean_the_same() {
    let w = World::new();
    w.say("a", "user", "Yeni otomobil kiraladım, kırmızı bir şey.");
    w.say("b", "user", "Kırmızı arabayı garaja koydum.");
    w.say("c", "user", "Otomatik kapı kırmızı yanıyor.");
    w.sync();
    let search = |text: &str| w.store.search(&Query { text: text.into(), limit: 9, ..Query::default() }).unwrap();
    // The word itself comes first, then the others; "oto" does not bring "otomatik".
    let found = search("araba");
    assert_eq!(found.hits.len(), 2);
    assert!(found.hits[0].text.contains("arabay") && found.hits[1].text.contains("otomobil"));
    assert!(found.synonyms.iter().any(|s| s.typed == "araba" && s.meant == "otomobil"));
    assert!(found.words.iter().any(|t| t == "otomobil"));
    let found = search("kırmızı arabamı");
    assert!(found.hits[0].text.contains("otomobil"), "{:?}", found.hits);
    // Nothing is said of words that brought nothing, and a phrase stays exact.
    assert!(search("garaja").synonyms.is_empty());
    assert!(search("hekim").synonyms.is_empty() && search("hekim").hits.is_empty());
    assert!(search("\"araba\"").synonyms.is_empty());
}

#[test]
fn phrases_are_exact_and_unwanted_words_are_left_out() {
    let w = World::new();
    w.say("a", "user", "The night train leaves from platform nine.");
    w.say("b", "user", "Nine people on the platform wait for a bus.");
    w.sync();
    assert_eq!(w.find("platform nine").len(), 2);
    assert_eq!(w.find("\"platform nine\"").len(), 1);
    assert_eq!(w.find("platform -bus").len(), 1);
    assert_eq!(w.find("platform -\"night train\"").len(), 1);
    assert!(w.find("\"nine platform\"").is_empty());
}

#[test]
fn archived_messages_are_found_and_not_doubled() {
    let w = World::new();
    w.say("a", "user", "Where does the İSTANBUL train leave?");
    w.say("b", "assistant", "From platform nine.");
    w.sync();
    assert_eq!(w.find("istanbul").len(), 1);
    // Rewritten from the start, with the same messages.
    let path = w.dir.path().join(format!("claude/projects/p/{CHAT}.jsonl"));
    let text = format!("{{}}\n{}", fs::read_to_string(&path).unwrap());
    fs::write(&path, text).unwrap();
    w.say("c", "user", "Thanks, Istanbul it is.");
    w.sync();
    assert_eq!(w.find("istanbul").len(), 2);
    assert_eq!(w.store.count(CHAT).unwrap(), 3);
    assert_eq!(w.store.chats(None, 10).unwrap()[0].title, "Where does the İSTANBUL train leave?");
}

#[test]
fn half_written_line_waits_and_broken_line_hides_nothing() {
    let w = World::new();
    w.say("a", "user", "first words");
    let path = w.dir.path().join(format!("claude/projects/p/{CHAT}.jsonl"));
    let whole = w.line("b", "user", "second words");
    let (start, rest) = whole.split_at(40);
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(format!("{}\n{start}", "[".repeat(200_000)).as_bytes()).unwrap();
    w.sync();
    assert_eq!(w.store.count(CHAT).unwrap(), 1);
    file.write_all(rest.as_bytes()).unwrap();
    w.sync();
    assert_eq!(w.store.count(CHAT).unwrap(), 2);
}

#[test]
fn search_covers_every_index_and_survives_a_merge() {
    let w = World::new();
    for i in 0..60 {
        w.say(&format!("m{i}"), "user", &format!("filler{i} {} pineapple{}", "word ".repeat(40), i % 7));
    }
    w.sync();
    let indexes: i64 = w.store.db.query_row("SELECT count(*) FROM shards", [], |r| r.get(0)).unwrap();
    assert!(indexes > 2, "{indexes}");
    // Similar words may follow, but the exact ones come first and are all there.
    let exact = || w.find("pineapple3").iter().take(9).filter(|t| t.contains("pineapple3")).count();
    assert_eq!(exact(), 9);
    while w.store.tidy(Duration::from_secs(5)).unwrap() {}
    assert_eq!(exact(), 9);
    assert!(w.find("filler59")[0].contains("filler59"));
}

#[test]
fn full_indexes_share_a_word_list_that_forgets_deleted_words() {
    let w = World::new();
    w.say("first", "user", "the xylophonist rehearses with a pineapple");
    for i in 0..60 {
        w.say(&format!("m{i}"), "user", &format!("filler{i} {}", "word ".repeat(40)));
    }
    w.sync();
    let upkeep = || {
        while w.store.tidy(Duration::from_secs(5)).unwrap() {}
        while w.store.list_words(Duration::from_secs(5)).unwrap() {}
    };
    let count = |sql: &str| w.store.db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    let search = |text: &str| w.store.search(&Query { text: text.into(), limit: 3, ..Query::default() }).unwrap();
    upkeep();
    assert_eq!(count("SELECT count(*) FROM listed"), count("SELECT count(*)-1 FROM shards"));
    let found = search("xylohponist");
    assert_eq!(found.spellings[0].meant, "xylophonist");
    w.store.forget_message(found.hits[0].id).unwrap();
    assert_eq!(count("SELECT count(*) FROM words"), 0);
    upkeep();
    assert!(count("SELECT count(*) FROM words") > 0);
    assert_eq!(count("SELECT count(*) FROM words WHERE word LIKE 'xylo%'"), 0);
    assert!(search("xylohponist").hits.is_empty());
}

#[test]
fn a_forgotten_message_leaves_no_trace_and_stays_away() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.say("b", "user", "something else entirely");
    w.sync();
    let id = w.store.latest(CHAT, true, 5, 100).unwrap()[1].id;
    let done = w.store.forget_message(id).unwrap();
    assert_eq!((done.count, done.wiped), (1, true));
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    assert!(w.find("xylophonist").is_empty());
    drop(w.store);
    for entry in fs::read_dir(w.dir.path().join("home")).unwrap().flatten() {
        let bytes = fs::read(entry.path()).unwrap_or_default();
        assert!(!bytes.windows(8).any(|b| b == b"xylophon"), "{:?}", entry.path());
    }
}

#[test]
fn a_forgotten_chat_takes_its_brain_along() {
    let w = World::new();
    w.say("a", "user", "secret plan");
    w.sync();
    w.store.write_brain(CHAT, "goal one", false, None).unwrap();
    w.store.write_brain(CHAT, "goal two", false, None).unwrap();
    assert_eq!(w.store.forget_session(CHAT).unwrap().count, 2);
    w.say("b", "user", "more of the secret plan");
    w.sync();
    assert!(w.find("secret").is_empty());
    let left: i64 = w.store.db.query_row("SELECT count(*) FROM brain_history", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
    assert!(w.store.chats(None, 10).unwrap().is_empty());
}

#[test]
fn brain_steps_back_and_forth_and_refuses_a_blind_write() {
    let w = World::new();
    let first = w.store.write_brain(GENERAL, "one\r\n", false, None).unwrap();
    assert_eq!(first.text, "one");
    let second = w.store.write_brain(GENERAL, "two", true, Some(first.saved)).unwrap();
    assert_eq!(second.text, "one\ntwo");
    assert_eq!(code(w.store.write_brain(GENERAL, "blind", false, Some(first.saved - 1))), "brain_changed");
    let back = w.store.step_brain(GENERAL, false, None).unwrap();
    assert_eq!((back.text.as_str(), back.redo), ("one", 1));
    assert_eq!(w.store.step_brain(GENERAL, true, None).unwrap().text, "one\ntwo");
    assert_eq!(code(w.store.write_brain(GENERAL, &"x".repeat(8001), false, None)), "brain_too_long");
}

#[test]
fn notes_are_edited_and_seen_where_they_belong() {
    let w = World::new();
    let id = w.store.save_note("Port", "the server listens on 8080", false).unwrap();
    w.store.save_note("", "everywhere note", true).unwrap();
    w.store.edit_note(id, "the server listens on 9090").unwrap();
    assert!(w.find("8080").is_empty());
    assert_eq!(w.find("9090").len(), 1);
    let project = w.store.project().to_owned();
    assert_eq!(w.store.notes(Some(&project), 10).unwrap().len(), 2);
    assert_eq!(w.store.notes(Some("elsewhere"), 10).unwrap().len(), 1);
    w.store.forget_message(id).unwrap();
    assert_eq!(code(w.store.edit_note(id, "again")), "note_gone");
}

#[test]
fn recall_brings_old_words_once_and_never_the_present_chat() {
    let w = World::new();
    let project = w.store.project().to_owned();
    for i in 0..30 {
        w.say(&format!("f{i}"), "assistant", &format!("ordinary talk number {i}"));
    }
    w.say("a", "assistant", "The Kubernetes ingress needs a wildcard certificate.");
    w.sync();
    let ask = "why did the kubernetes ingress reject our wildcard certificate";
    assert!(w.store.recall(CHAT, &project, ask).unwrap().is_empty());
    assert_eq!(w.store.recall("other", &project, ask).unwrap().len(), 1);
    assert!(w.store.recall("other", &project, ask).unwrap().is_empty());
}

#[test]
fn recall_stays_silent_when_it_would_only_cost() {
    let w = World::new();
    let project = w.store.project().to_owned();
    for i in 0..30 {
        w.say(&format!("f{i}"), "assistant", &format!("ordinary talk number {i}"));
    }
    let rule = "Kubernetes releases always need a signed wildcard certificate from the platform team.";
    w.say("a", "assistant", rule);
    w.sync();
    // Too short to tell what is meant.
    assert!(w.store.recall("other", &project, "kubernetes certificate?").unwrap().is_empty());
    // Already in the rules Claude reads in every session.
    let ask = "which wildcard certificate do kubernetes releases need when signed";
    let file = w.store.paths.claude.join("CLAUDE.md");
    std::fs::create_dir_all(&w.store.paths.claude).unwrap();
    std::fs::write(&file, format!("# Rules\n- {rule}\n")).unwrap();
    assert!(w.store.recall("other", &project, ask).unwrap().is_empty());
    assert_eq!(w.store.stands_in(rule), Some(file.clone()));
    assert_eq!(w.store.stands_in("The staging cluster moved to Frankfurt last week."), None);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(w.store.recall("other", &project, ask).unwrap().len(), 1);
}

#[test]
fn a_very_long_text_is_recalled_only_for_three_words() {
    let w = World::new();
    let project = w.store.project().to_owned();
    for i in 0..30 {
        w.say(&format!("f{i}"), "assistant", &format!("ordinary talk number {i}"));
    }
    let filler = "unrelated release notes. ".repeat(1000);
    w.say("long", "assistant", &format!("{filler} kubernetes wildcard {filler}"));
    w.sync();
    assert!(w.store.recall("other", &project, "the kubernetes wildcard broke").unwrap().is_empty());
    w.say("short", "assistant", "kubernetes wildcard");
    w.sync();
    assert_eq!(w.store.recall("other", &project, "the kubernetes wildcard broke").unwrap().len(), 1);
}

#[test]
fn summaries_do_not_crowd_out_what_was_said() {
    let w = World::new();
    for i in 0..6 {
        let line = json!({"type": "user", "uuid": format!("s{i}"), "sessionId": format!("chat{i}"),
            "isCompactSummary": true, "message": {"role": "user", "content": "walrus walrus walrus"}});
        w.file(&format!("claude/projects/p/chat{i}.jsonl"), &format!("{line}\n"));
    }
    w.say("u", "user", "a long remark in which the walrus is named only once among many other words");
    w.sync();
    let query = Query { text: "walrus".into(), limit: 3, everywhere: true, ..Query::default() };
    let roles: Vec<Role> = w.store.search(&query).unwrap().hits.iter().map(|h| h.role).collect();
    assert_eq!(roles, [Role::Summary, Role::User, Role::Summary]);
}

#[test]
fn messages_page_both_ways() {
    let w = World::new();
    for i in 0..9 {
        w.say(&format!("m{i}"), "user", &format!("line {i}"));
    }
    w.sync();
    let all = w.store.messages(CHAT, 0, false, 200, None).unwrap();
    let back = w.store.messages(CHAT, all[5].id, true, 3, None).unwrap();
    assert_eq!(back.iter().map(|l| &*l.text).collect::<Vec<_>>(), ["line 2", "line 3", "line 4"]);
    let (past, next) = w.store.around(all[1].id, 3, 2, 100).unwrap();
    assert_eq!((past.len(), next.len()), (1, 2));
    assert_eq!(w.store.strip(CHAT).unwrap().len(), 9);
}

#[test]
fn catalog_knows_what_is_off_and_never_shows_keys() {
    let w = World::new();
    w.file("claude/skills/alpha/SKILL.md", "---\nname: alpha\ndescription: Bakes bread\n---\nSteps");
    w.file("claude/skills/beta/SKILL.md", "---\nname: beta\ndescription: Paints walls\n---\nSteps");
    w.file("claude/agents/reviewer (strict).md", "---\nname: reviewer (strict)\ndescription: Reviews\n---\n");
    w.file(
        "claude/settings.json",
        &json!({"skillOverrides": {"beta": "off"},
        "permissions": {"deny": ["Agent(reviewer \\(strict\\))"]}})
        .to_string(),
    );
    w.file(
        "claude.json",
        &json!({"mcpServers": {"tracker": {"command": "x", "env": {"KEY": "hunter2hunter2"}}}}).to_string(),
    );
    let plugin = w.dir.path().join("plug");
    w.file(
        "claude/plugins/installed_plugins.json",
        &json!({"plugins": {"tools@shop": [{"installPath": plugin}]}}).to_string(),
    );
    w.file("plug/.mcp.json", "{ broken");
    w.file("plug/skills/gamma/SKILL.md", "no header, but words");
    w.file("app/acc/local-agent-mode-sessions/skills-plugin/1/2/skills/delta/SKILL.md", "---\nname: delta\n---\n");
    w.store.sync_catalog().unwrap();
    let all: Vec<_> = w.store.catalog("", None).unwrap().into_iter().map(|e| (e.name, e.kind, e.off)).collect();
    let is = |name: &str, kind: &str, off: bool| all.contains(&(name.to_owned(), kind.to_owned(), off));
    assert!(is("alpha", "skill", false) && is("beta", "skill", true), "{all:?}");
    assert!(is("reviewer (strict)", "agent", true) && is("tracker", "mcp", false), "{all:?}");
    assert!(is("tools@shop", "plugin", true) && is("gamma", "plugin-skill", true), "{all:?}");
    assert!(is("delta", "app-skill", false) && all.len() == 7, "{all:?}");
    let hit = &w.store.catalog("bread", None).unwrap()[0];
    assert!(w.store.catalog_entry(hit.id).unwrap().1.contains("Steps"));
    let leaks: i64 =
        w.store.db.query_row("SELECT count(*) FROM catalog WHERE text LIKE '%hunter2%'", [], |r| r.get(0)).unwrap();
    assert_eq!(leaks, 0);
    fs::remove_file(w.dir.path().join("claude/skills/alpha/SKILL.md")).unwrap();
    w.store.sync_catalog().unwrap();
    assert!(w.store.catalog("bread", None).unwrap().is_empty());
}

#[test]
fn old_archive_moves_in_with_its_numbers() {
    let w = World::new();
    let file = w.dir.path().join("old.db");
    let cwd = w.dir.path().join("work").to_string_lossy().into_owned();
    let old = Connection::open(&file).unwrap();
    old.execute_batch(
        "CREATE TABLE files(path TEXT PRIMARY KEY, offset INTEGER);
         CREATE TABLE sessions(id TEXT PRIMARY KEY, project TEXT, cwd TEXT);
         CREATE TABLE messages(id INTEGER PRIMARY KEY, uuid TEXT, session TEXT, ts TEXT, role TEXT, text TEXT);
         CREATE TABLE recalled(session TEXT, id INTEGER); CREATE TABLE titles(session TEXT, title TEXT);
         CREATE TABLE settings(key TEXT, value TEXT);
         CREATE TABLE brain_history(id INTEGER PRIMARY KEY, session TEXT, ts TEXT, text TEXT);
         INSERT INTO titles VALUES('s1','Bread');
         INSERT INTO brain_history VALUES(1,'s1','2026-12-01T10:00:00Z','older');",
    )
    .unwrap();
    for (id, project) in [("s1", "p"), ("s1:agent-x", "p"), ("notes:p", "p"), ("brain:s1", "p"), ("catalog", "p")] {
        old.execute("INSERT INTO sessions VALUES(?,?,?)", [id, project, &cwd]).unwrap();
    }
    for (id, uuid, session, role, text) in [
        (4, "u4", "s1", "user", "bake sourdough"),
        (6, "u6", "s1", "assistant", ""),
        (9, "x:u9", "s1:agent-x", "agent", "sourdough report"),
        (11, "n1", "notes:p", "note", "buy flour"),
        (12, "brain:s1", "brain:s1", "brain", "goal: bread"),
        (13, "c", "catalog", "skill", "not wanted"),
    ] {
        old.execute(
            "INSERT INTO messages VALUES(?,?,?,'2026-12-01T10:00:00.000Z',?,?)",
            rusqlite::params![id, uuid, session, role, text],
        )
        .unwrap();
    }
    drop(old);

    // An import that broke off right at its start: nobody may take the numbers that are still to come.
    w.store.db.execute("INSERT INTO settings VALUES('legacy_at','0')", []).unwrap();
    w.say("new", "user", "rye crackers");
    w.sync();
    assert!(w.find("rye").is_empty());
    assert_eq!(code(w.store.write_brain("*", "goal", false, None)), "importing");

    assert_eq!(w.store.import_legacy(&file).unwrap(), 4);
    w.sync();
    assert_eq!(w.find("rye").len(), 1);
    assert_eq!(w.store.message(4).unwrap().1.text, "bake sourdough");
    assert_eq!(w.store.message(9).unwrap().1.role, Role::Agent.name());
    assert_eq!(w.store.brain("s1").unwrap().text, "goal: bread");
    assert_eq!(w.store.step_brain("s1", false, None).unwrap().text, "older");
    let project = w.store.project().to_owned();
    assert_eq!(w.store.notes(Some(&project), 5).unwrap().len(), 1);
    assert_eq!(w.store.chats(None, 5).unwrap()[1].title, "Bread");
    assert_eq!(code(w.store.import_legacy(&file)), "not_empty");
}

#[test]
fn backup_is_complete_and_clears_an_interrupted_one() {
    let w = World::new();
    w.say("a", "user", "keep me");
    w.sync();
    let stale = w.file("home/backups/archive-1.db.partial", "half");
    let made = w.store.backup().unwrap();
    assert!(!stale.exists());
    let copy = Connection::open(made).unwrap();
    assert_eq!(copy.query_row("SELECT count(*) FROM messages", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn a_damaged_archive_is_an_error_and_not_a_panic() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("home")).unwrap();
    fs::write(dir.path().join("home/archive.db"), "not a database at all, by any measure".repeat(50)).unwrap();
    assert!(Store::open(paths(&dir), Duration::from_millis(200)).is_err());
}

#[test]
fn only_a_deletion_asks_for_a_merge_of_the_index() {
    let w = World::new();
    w.say("a", "user", "purple walrus");
    w.sync();
    let waiting =
        || w.store.db.query_row("SELECT count(*) FROM shards WHERE tidy=1", [], |r| r.get::<_, i64>(0)).unwrap();
    w.store.write_brain(CHAT, "goal: one", false, None).unwrap();
    w.store.write_brain(CHAT, "goal: two", false, None).unwrap();
    assert_eq!(waiting(), 0);
    let id = w.store.search(&Query { text: "walrus".into(), limit: 1, ..Query::default() }).unwrap().hits[0].id;
    w.store.write(|tx| crate::store::erase(tx, &[id], true)).unwrap();
    assert_eq!(waiting(), 1);
}

#[test]
fn repeated_summaries_do_not_crowd_out_messages() {
    let w = World::new();
    for i in 0..6 {
        let line = w.line(&format!("s{i}"), "user", &format!("quokka plan quokka plan, version {i}"));
        let mut record: serde_json::Value = serde_json::from_str(&line).unwrap();
        record["isCompactSummary"] = true.into();
        w.raw(&format!("{record}\n"));
    }
    let long = "words about something else ".repeat(30);
    w.say("u", "user", &format!("the quokka plan is mine {long}"));
    w.sync();
    let query = Query { text: "quokka plan".into(), limit: 3, ..Query::default() };
    let roles: Vec<Role> = w.store.search(&query).unwrap().hits.into_iter().map(|h| h.role).collect();
    assert_eq!(roles, [Role::Summary, Role::User, Role::Summary]);
}

#[test]
fn a_forgotten_text_leaves_every_place_and_stays_away() {
    let w = World::new();
    w.say("a", "user", "my key is Zq7xylophon9 keep it");
    w.say("b", "assistant", "something else entirely");
    w.say("c", "assistant", &format!("{} zq7XYLOPHON9", "a long answer ".repeat(60)));
    w.sync();
    w.store.write_brain(CHAT, "old: Zq7xylophon9", false, None).unwrap();
    let brain = w.store.write_brain(CHAT, "goal: green\nkey Zq7xylophon9 here", false, None).unwrap();
    w.store.save_note("", "note Zq7xylophon9", true).unwrap();
    w.store.db.execute("INSERT INTO titles VALUES(?, 'about Zq7xylophon9')", [CHAT]).unwrap();

    let found = w.store.find_text(" zq7xylophon9 ").unwrap();
    assert_eq!((found.count, found.kept, found.newest.len()), (6, 1, 4));
    assert_eq!(code(w.store.forget_text("zq7xylophon9", 5)), "count_changed");
    assert_eq!(w.store.find_text("zq7xylophon9").unwrap(), found);

    let done = w.store.forget_text("zq7xylophon9", 6).unwrap();
    assert_eq!((done.count, done.wiped), (6, true));
    assert_eq!(w.store.brain(CHAT).unwrap().text, "goal: green\nkey [deleted] here");
    assert_eq!(code(w.store.write_brain(CHAT, "stale", false, Some(brain.saved))), "brain_changed");
    w.say("a", "user", "my key is Zq7xylophon9 keep it");
    w.sync();
    assert_eq!(w.store.find_text("zq7xylophon9").unwrap().count, 0);
    assert_eq!(w.find("entirely").len(), 1);
    drop(w.store);
    for entry in fs::read_dir(w.dir.path().join("home")).unwrap().flatten() {
        let bytes = fs::read(entry.path()).unwrap_or_default().to_ascii_lowercase();
        assert!(!bytes.windows(8).any(|b| b == b"xylophon"), "{:?}", entry.path());
    }
}

#[test]
fn a_text_is_also_found_inside_the_json_of_a_tool_call() {
    let w = World::new();
    w.say("a", "assistant", r#"Read {"file_path":"C:\\secret\\plan.txt"}"#);
    w.say("b", "user", r"look at C:\Secret\plan.txt");
    w.sync();
    assert_eq!(w.store.find_text(r"c:\secret\plan").unwrap().count, 2);
    assert_eq!(code(w.store.find_text(" ab ")), "short_text");
    assert_eq!(code(w.store.find_text(&"x".repeat(1001))), "long_text");
}

#[test]
fn a_summary_loses_only_the_forgotten_text() {
    let w = World::new();
    w.say("a", "user", "hello there");
    w.sync();
    w.store.db.execute("UPDATE messages SET role=4 WHERE uuid='a'", []).unwrap();
    assert_eq!(w.store.forget_text("there", 1).unwrap().count, 1);
    assert_eq!(w.find("hello"), ["hello [deleted]"]);
}

#[test]
fn secrets_stored_before_are_found_and_hidden() {
    let w = World::new();
    w.say("a", "user", "The walrus key is here.");
    w.say("b", "user", "Nothing to see.");
    w.sync();
    assert!(w.store.shield().unwrap().is_none());
    let secret = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    let id: i64 = w.store.db.query_row("SELECT min(id) FROM messages", [], |r| r.get(0)).unwrap();
    // As an older version, which did not know this shape, would have stored it.
    w.store.write(|tx| crate::store::rewrite(tx, id, &format!("The walrus key is {secret} for now."))).unwrap();
    let found = w.store.find_leaks().unwrap();
    assert_eq!((found.count, found.newest), (1, vec![id]));
    assert_eq!(code(w.store.mask_leaks(2)), "count_changed");
    assert!(w.store.text_of(id).unwrap().contains(&secret));
    w.store.mask_leaks(1).unwrap();
    let text = w.store.text_of(id).unwrap();
    assert!(!text.contains(&secret) && text.starts_with("The walrus key is"), "{text}");
    assert_eq!(w.find("walrus").len(), 1);
    assert_eq!(w.store.find_leaks().unwrap().count, 0);
    assert!(!w.store.shield().unwrap().unwrap().outdated);
}

#[test]
fn secrets_in_paths_and_gaps_of_the_file_go_too() {
    let w = World::new();
    w.say("a", "user", "The walrus sleeps.");
    w.sync();
    let secret = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    let db = &w.store.db;
    // As an earlier version left it: deleted text stayed in the file.
    db.execute_batch("PRAGMA secure_delete=OFF; DELETE FROM settings WHERE key='scrubbed'").unwrap();
    db.execute("INSERT INTO titles VALUES('gone', ?)", [&secret]).unwrap();
    db.execute("DELETE FROM titles WHERE session='gone'", []).unwrap();
    db.execute("INSERT INTO touched VALUES(1, ?, 1)", [format!("/x/{secret}.txt")]).unwrap();
    db.pragma_update(None, "secure_delete", true).unwrap();
    assert_eq!(w.store.find_leaks().unwrap().count, 1);
    assert!(w.store.mask_leaks(1).unwrap().wiped);
    let path: String = db.query_row("SELECT path FROM touched", [], |r| r.get(0)).unwrap();
    assert_eq!(path, "/x/[REDACTED].txt");
    let file = std::fs::read(w.store.paths.database()).unwrap();
    assert!(!file.windows(secret.len()).any(|part| part == secret.as_bytes()));
    assert!(w.store.setting("wipe").unwrap().is_none());
    assert!(!w.store.has_backups());
    w.store.backup().unwrap();
    assert!(w.store.has_backups());
}

fn answer(id: &str, output: i64) -> String {
    json!({"type": "assistant", "uuid": format!("{id}{output}"), "sessionId": CHAT,
        "timestamp": "2026-12-01T10:00:00.000Z",
        "message": {"id": id, "model": "m", "role": "assistant", "content": [{"type": "text", "text": id}],
            "usage": {"input_tokens": 1, "output_tokens": output, "cache_read_input_tokens": 100}}})
    .to_string()
        + "\n"
}

#[test]
fn tokens_of_an_answer_in_several_lines_count_once() {
    let w = World::new();
    w.say("a", "user", "Count the walruses.");
    w.raw(&answer("m1", 5));
    w.raw(&answer("m1", 9));
    w.sync();
    let read = || w.store.read_usage(Duration::from_secs(5)).unwrap();
    read();
    w.raw(&answer("m2", 20));
    w.sync();
    read();
    read();
    let usage = w.store.usage(3650).unwrap();
    assert!(usage.complete);
    assert_eq!((usage.total.input, usage.total.output, usage.total.read), (2, 29, 200));
    assert_eq!((usage.chats, usage.projects.len()), (1, 1));
    w.store.forget_session(CHAT).unwrap();
    read();
    assert_eq!(w.store.usage(3650).unwrap().total.all(), 0);
}

#[test]
fn what_the_memory_gave_is_weighed_against_the_whole_chat() {
    let w = World::new();
    w.say("a", "user", &"walrus ".repeat(500));
    w.sync();
    w.store.note_served(&[(CHAT, 100)]);
    w.store.note_served(&[(CHAT, 50), ("unknown", 9)]);
    let memory = w.store.usage(3650).unwrap().memory;
    assert_eq!((memory.given, memory.times), (150, 2));
    assert!((3400..3600).contains(&memory.whole), "{}", memory.whole);
}

#[test]
fn a_solved_error_comes_back_once_per_chat() {
    let w = World::new();
    let error = "error: failed to remove file antimatter.exe: Access is denied (os error 5)";
    let old = w.store.learn(error, "The program was running.", "Wait.").unwrap();
    let new = w.store.learn(error, "The program was running.", "Stop the program first.").unwrap();
    assert!(new.everywhere);
    let again = "cargo: error: failed to remove file C:/x/other.exe because access is denied";
    let found = w.store.lessons_for(CHAT, again).unwrap();
    assert_eq!(found.iter().map(|e| e.id).collect::<Vec<_>>(), [new.id]);
    assert_eq!(found[0].why, "Stop the program first.");
    assert!(w.store.lessons_for(CHAT, again).unwrap().is_empty());
    assert_eq!(w.store.lessons_for("another", again).unwrap().len(), 1);
    assert!(w.store.lessons_for("third", "error: file not found").unwrap().is_empty());
    // Without the newer lesson the older one holds again.
    w.store.forget_message(new.id).unwrap();
    assert_eq!(w.store.lessons_for("third", again).unwrap()[0].id, old.id);
    assert_eq!(code(w.store.learn("x", "y", " ")), "empty_note");
}

#[test]
fn a_decision_names_its_source_and_warns_of_an_older_one() {
    use crate::ledger::{Decided, EntryKind, NewDecision};
    let w = World::new();
    w.say("a", "user", "Use Rust for the walrus server.");
    w.say("b", "assistant", "Done.");
    w.sync();
    let decide = |decision: &'static str, replaces, keep_both| {
        w.store
            .decide(&NewDecision {
                decision,
                reason: "Because.\nReally.",
                session: Some(CHAT),
                replaces,
                keep_both,
                ..NewDecision::default()
            })
            .unwrap()
    };
    let Decided::Saved(first) = decide("Write the walrus server in Rust", None, false) else { panic!() };
    assert_eq!(first.source.as_ref().unwrap().text, "Use Rust for the walrus server.");
    assert_eq!((first.what.as_str(), first.why.as_str()), ("Write the walrus server in Rust", "Because.\nReally."));
    let Decided::Conflict(old) = decide("Write the walrus server in Python", None, false) else { panic!() };
    assert_eq!(old[0].id, first.id);
    assert!(matches!(decide("Paint the logo blue", None, false), Decided::Saved(_)));
    let Decided::Saved(second) = decide("Write the walrus server in Python", Some(first.id), false) else { panic!() };
    let all = w.store.ledger(Some(EntryKind::Decision), None, Some("walrus server"), 9).unwrap();
    assert_eq!(
        all.iter().map(|e| (e.id, e.replaced)).collect::<Vec<_>>(),
        [(second.id, None), (first.id, Some(second.id))]
    );
    // Entries are searched like notes, but the list of notes does not repeat them.
    assert!(w.find("walrus Python").iter().any(|t| t.starts_with("Decision:")));
    assert!(w.store.notes(None, 9).unwrap().is_empty());
    // The source goes, the decision stays.
    w.store.forget_message(first.source.unwrap().id).unwrap();
    assert!(w.store.ledger(None, None, None, 9).unwrap().iter().all(|e| e.source.is_none()));
}

#[test]
fn the_timeline_tells_the_days_apart() {
    let w = World::new();
    w.say("a", "user", "Feed the walrus.");
    w.raw(&w.line("b", "user", "Wash the walrus.").replace("12-01T", "12-03T"));
    w.sync();
    let day = |text| crate::timeline::read_date(text).unwrap();
    let week = w.store.timeline(day("2026-12-01"), 7).unwrap();
    assert_eq!(week.days.iter().map(|d| d.date.as_str()).collect::<Vec<_>>(), ["2026-12-03", "2026-12-01"]);
    assert_eq!((week.total.chats, week.total.requests), (1, 2));
    assert_eq!(week.days[1].chats[0].asked[0].text, "Feed the walrus.");
    let one = w.store.timeline(day("2026-12-02"), 1).unwrap();
    assert!(one.days.is_empty());
    assert_eq!(code(crate::timeline::read_date("yesterday")), "bad_date");
}

fn id_of(w: &World, text: &str) -> i64 {
    let query = Query { text: text.into(), limit: 1, ..Query::default() };
    w.store.search(&query).unwrap().hits[0].id
}

fn number(w: &World, sql: &str) -> i64 {
    w.store.db.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Everything the archive counts about its chats, to see that nothing is off after going back.
fn tally(w: &World) -> Vec<(String, i64, i64, i64, i64)> {
    let mut rows = w.store.db.prepare("SELECT id, count, chars, first_ts, last_ts FROM sessions ORDER BY id").unwrap();
    let rows = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn a_trashed_message_comes_back_as_it_was() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.say("b", "assistant", "something else entirely");
    w.sync();
    let before = tally(&w);
    let id = id_of(&w, "xylophonist");
    w.store.trash_message(id).unwrap();
    assert!(w.find("xylophonist").is_empty());
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    assert!(w.find("xylophonist").is_empty());
    let entry = &w.store.trash(10).unwrap()[0];
    assert_eq!(entry.count, 1);
    assert_eq!(w.store.restore(entry.n).unwrap(), crate::trash::Restored { count: 1, left: 0 });
    assert_eq!(id_of(&w, "xylophonist"), id);
    assert_eq!(tally(&w), before);
    assert!(w.store.trash(10).unwrap().is_empty());
    assert_eq!(number(&w, "SELECT count(*) FROM trash_rows"), 0);
}

#[test]
fn a_trashed_chat_comes_back_with_its_brain_and_goes_on() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.say("b", "assistant", "a fine marimba");
    w.sync();
    w.store.write_brain(CHAT, "goal: a quartet", false, None).unwrap();
    w.store.write_brain(CHAT, "goal: a quintet", false, None).unwrap();
    w.store.trash_session(CHAT).unwrap();
    assert!(w.find("xylophonist").is_empty());
    assert!(w.find("quintet").is_empty());
    w.say("c", "user", "a late glockenspiel");
    w.sync();
    assert!(w.find("glockenspiel").is_empty(), "a deleted chat must not be archived on");
    let n = w.store.trash(10).unwrap()[0].n;
    w.store.restore(n).unwrap();
    w.sync();
    assert_eq!(w.find("xylophonist").len(), 1);
    assert_eq!(w.find("quintet").len(), 1);
    assert_eq!(w.find("glockenspiel").len(), 1, "what was said in between is taken in too");
    assert_eq!(number(&w, "SELECT count(*) FROM brain_history"), 1);
}

#[test]
fn emptying_the_trash_leaves_no_trace() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    w.store.trash_message(id_of(&w, "xylophonist")).unwrap();
    let done = w.store.empty_trash(None).unwrap();
    assert!(done.wiped);
    assert!(w.store.trash(10).unwrap().is_empty());
    assert_eq!(code(w.store.restore(1)), "no_trash");
    for entry in fs::read_dir(w.dir.path().join("home")).unwrap().flatten() {
        let bytes = fs::read(entry.path()).unwrap_or_default();
        assert!(!bytes.windows(11).any(|b| b == b"xylophonist"), "{:?}", entry.path());
    }
}

#[test]
fn deleting_by_text_and_hiding_secrets_reach_the_trash() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.say("b", "user", "an ordinary marimba");
    w.sync();
    w.store.trash_message(id_of(&w, "xylophonist")).unwrap();
    w.store.trash_message(id_of(&w, "marimba")).unwrap();
    let found = w.store.find_text("xylophonist").unwrap();
    assert_eq!(found.count, 1);
    w.store.forget_text("xylophonist", 1).unwrap();
    assert_eq!(w.store.find_text("xylophonist").unwrap().count, 0);
    assert_eq!(number(&w, "SELECT count(*) FROM trash WHERE title LIKE '%xylo%'"), 0);
    assert_eq!(w.store.trash(10).unwrap().len(), 1, "an entry with nothing left in it goes");
    // A secret from before its shape was known.
    let secret = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0".repeat(2));
    w.store.db.execute("UPDATE trash_rows SET text=?", [format!("key {secret}")]).unwrap();
    let leaks = w.store.find_leaks().unwrap();
    assert_eq!(leaks.count, 1);
    w.store.mask_leaks(1).unwrap();
    assert_eq!(w.store.find_leaks().unwrap().count, 0);
}

#[test]
fn compressing_shortens_tool_output_only_and_can_be_undone() {
    let w = World::new();
    let long = |word: &str| format!("start{word} {} middle{word} {} end{word}", "x ".repeat(2000), "y ".repeat(2000));
    let output = json!({"type": "user", "uuid": "t", "sessionId": CHAT, "cwd": w.dir.path().join("work"),
        "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "x", "content": long("tool")}]}});
    w.say("a", "user", &long("user"));
    w.raw(&format!("{output}\n"));
    w.sync();
    let before = tally(&w);
    let room = w.store.compressible(Scope::Chat(CHAT)).unwrap();
    assert_eq!(room.count, 1);
    let done = w.store.compress(Scope::Chat(CHAT)).unwrap();
    assert!(done.count == 1 && done.chars < room.chars && done.chars > room.chars - 200, "{done:?} {room:?}");
    assert_eq!(tally(&w)[0].1, before[0].1);
    assert_eq!(tally(&w)[0].2, before[0].2 - done.chars);
    assert!(w.find("middletool").is_empty());
    assert_eq!((w.find("starttool").len(), w.find("endtool").len(), w.find("middleuser").len()), (1, 1, 1));
    assert_eq!(w.store.compressible(Scope::Chat(CHAT)).unwrap().count, 0);
    let n = w.store.trash(10).unwrap()[0].n;
    w.store.restore(n).unwrap();
    assert_eq!(w.find("middletool").len(), 1);
    assert_eq!(tally(&w), before);
}

#[test]
fn everything_can_go_and_come_back() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    w.store.save_note("Plan", "a marimba quartet", false).unwrap();
    let count = w.store.everything().unwrap();
    assert_eq!(count, 2);
    for wrong in [count + 5_000, count + 1, -1, i64::MIN, i64::MAX] {
        assert_eq!(code(w.store.forget_everything(wrong, false)), "count_changed", "{wrong}");
    }
    let done = w.store.forget_everything(count, false).unwrap();
    assert_eq!((done.gone.count, done.gone.wiped), (2, true));
    let name = done.backup.unwrap().file_name().unwrap().to_str().unwrap().to_owned();
    assert_eq!(w.store.everything().unwrap(), 0);
    w.sync();
    assert!(w.find("xylophonist").is_empty() && w.find("marimba").is_empty());
    let bytes = fs::read(w.dir.path().join("home/archive.db")).unwrap();
    assert!(!bytes.windows(11).any(|b| b == b"xylophonist"));
    w.say("b", "user", "a new glockenspiel");
    w.sync();
    assert_eq!(w.find("glockenspiel").len(), 1, "archiving goes on");
    assert_eq!(w.store.backups().unwrap().len(), 1);
    w.store.restore_backup(&name).unwrap();
    assert_eq!((w.find("xylophonist").len(), w.find("marimba").len()), (1, 1));
    w.sync();
    assert_eq!(w.find("glockenspiel").len(), 1, "what was said since then is read again");
    assert_eq!(w.store.backups().unwrap().len(), 2);
    w.store.delete_backup(&name).unwrap();
    assert_eq!(w.store.backups().unwrap().len(), 1);
}

#[test]
fn going_back_keeps_what_the_user_set_since() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    w.store.set_setting("skip:old", Some("1")).unwrap();
    let name = w.store.backup().unwrap().file_name().unwrap().to_str().unwrap().to_owned();
    w.store.set_setting("skip:old", None).unwrap();
    w.store.set_setting("skip:private", Some("1")).unwrap();
    w.store.set_setting("gemini_way", Some("key")).unwrap();
    w.store.trash_session(CHAT).unwrap();
    w.store.restore_backup(&name).unwrap();
    let has = |key: &str| w.store.setting(key).unwrap().is_some();
    assert!(has("skip:private") && has("gemini_way") && !has("skip:old"));
    assert!(!has(&format!("skip:{CHAT}")), "the chat is back, so it is archived again");
    assert_eq!(w.find("xylophonist").len(), 1);
}

#[test]
fn a_backup_with_a_trigger_is_refused() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    let path = w.store.backup().unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TRIGGER t AFTER INSERT ON settings BEGIN DELETE FROM sessions; END;")
        .unwrap();
    assert_eq!(code(w.store.restore_backup(path.file_name().unwrap().to_str().unwrap())), "bad_backup");
}

#[test]
fn for_good_means_without_a_backup() {
    let w = World::new();
    w.say("a", "user", "the xylophonist rehearses");
    w.sync();
    assert_eq!(w.store.forget_everything(1, true).unwrap().backup, None);
    assert!(w.store.backups().unwrap().is_empty());
}

#[test]
fn only_listed_backups_can_be_touched() {
    let w = World::new();
    for name in ["../archive.db", "archive.db", "..\\archive-1.db", ""] {
        assert_eq!(code(w.store.delete_backup(name)), "no_backup", "{name}");
        assert_eq!(code(w.store.restore_backup(name)), "no_backup", "{name}");
    }
    let odd = w.file("home/backups/archive-odd.db", "not a database");
    assert!(w.store.restore_backup("archive-odd.db").is_err());
    assert!(odd.exists() && w.store.everything().is_ok());
}

#[test]
fn a_command_that_failed_is_told_once_before_it_runs_again() {
    let w = World::new();
    let known = |command: &str| crate::guard::failed_before(&paths(&w.dir), "p", command).unwrap();
    let fail = |chat: &str| {
        w.store.note_failure(chat, "p", "", "cargo  build", "error: linker `link.exe` not found at line 12").unwrap();
    };
    let warn = |chat: &str| w.store.warning(chat, "p", "cargo build").unwrap();
    assert!(!known("cargo build"));
    fail("one");
    assert!(known("cargo build") && !known("cargo test"));
    // Once may be chance, and nothing is known that helps.
    assert!(warn("two").is_none());
    fail("one");
    assert!(warn("one").is_none(), "this chat has seen it");
    fail("one");
    let said = warn("two").unwrap();
    assert!(said.times == 3 && said.error.contains("linker"));
    // It ran and did not fail, so it is forgotten.
    assert!(warn("three").is_none());
    assert!(!known("cargo build"));

    // With a lesson once is enough, and the lesson comes along.
    w.store.learn("linker `link.exe` not found", "", "Install the C++ build tools").unwrap();
    fail("one");
    assert_eq!(warn("four").unwrap().lessons.len(), 1);
}

#[test]
fn what_was_said_again_and_again_becomes_a_rule_only_when_accepted() {
    let w = World::new();
    w.say("a", "user", "Hayır, commit mesajını İngilizce yazma dedim.");
    w.say("b", "user", "Yine aynı, commit mesajı İngilizce olmuş, yazma demiştim.");
    w.sync();
    assert!(w.store.habits().unwrap().is_empty(), "twice in one chat is not enough");
    w.say("c", "user", "Commit mesajını bir daha İngilizce yazma.");
    w.say("d", "user", "Şimdi hava durumunu göster.");
    w.sync();
    let found = w.store.habits().unwrap();
    assert_eq!((found.len(), found[0].said.len()), (1, 3));
    assert!(!w.store.rules_file().exists());
    assert_eq!(code(w.store.accept_habit(found[0].id, "  ")), "bad_rule");
    assert_eq!(code(w.store.accept_habit(-5, "x")), "no_habit");
    w.file("home/rules.md", "# Mine\n- keep this");
    w.store.accept_habit(found[0].id, "Commit mesajları Türkçe yazılır.\n# not a heading").unwrap();
    let rules = fs::read_to_string(w.store.rules_file()).unwrap();
    assert_eq!(rules, "# Mine\n- keep this\n- Commit mesajları Türkçe yazılır. # not a heading\n");
    assert!(w.store.habits().unwrap().is_empty());
}

#[test]
fn notes_about_missing_files_and_other_numbers_are_stale() {
    let w = World::new();
    w.file("work/there.txt", "x");
    // The short form of a name on Windows ("RUNNER~1") counts as a placeholder, so the full one is used.
    let work = w.dir.path().join("work").canonicalize().unwrap();
    let work = Path::new(work.to_str().unwrap().trim_start_matches(r"\\?\")).to_owned();
    let (there, gone) = (work.join("there.txt"), work.join("gone.txt"));
    let note = |text: &str| w.store.save_note("", text, false).unwrap();
    note(&format!("The plan is in {} for now", there.display()));
    note(&format!("The list is in {} for now", gone.display()));
    note("The preview server listens on port 8080 locally");
    note("The preview server listens on port 9090 locally");
    let found = w.store.stale().unwrap();
    // The temporary folder of a Linux computer is not one of those that are looked at.
    assert_eq!(found.len(), if cfg!(windows) { 2 } else { 1 });
    let old = found.iter().find(|s| s.text.contains("8080")).unwrap();
    assert!(matches!(&old.why, crate::stale::Why::Contradicts { text, .. } if text.contains("9090")));
    w.store.still_right(&old.key).unwrap();
    assert!(w.store.stale().unwrap().iter().all(|s| !s.text.contains("8080")));
    assert_eq!(code(w.store.still_right("x")), "bad_key");
}

#[test]
fn work_put_off_is_listed_until_it_is_ticked_off() {
    let w = World::new();
    w.say("a", "user", "Güzel oldu. Karanlık temayı sonra yaparız.");
    w.sync();
    let found = w.store.open_ends().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].text, "Karanlık temayı sonra yaparız");
    w.store.close_end(&found[0].key).unwrap();
    assert!(w.store.open_ends().unwrap().is_empty());
}

#[test]
fn nothing_is_kept_of_a_private_folder() {
    let w = World::new();
    let work = w.dir.path().join("work");
    w.say("a", "user", "Before it was private: walrus.");
    w.sync();
    w.store.set_private_folder(&work.to_string_lossy(), true).unwrap();
    w.say("b", "user", "Now it is private: narwhal.");
    w.sync();
    assert!(w.find("narwhal").is_empty());
    assert_eq!(w.find("walrus").len(), 1);
    let inside = work.join("deeper").to_string_lossy().into_owned();
    assert!(w.store.is_private("any", &inside).unwrap());
    assert!(!w.store.is_private("any", &format!("{}x", work.to_string_lossy())).unwrap());
    w.store.note_failure("any", "p", &inside, "make", "error: secret plan").unwrap();
    assert!(!crate::guard::failed_before(&paths(&w.dir), "p", "make").unwrap());
    assert!(w.store.set_private_folder(&work.to_string_lossy(), false).unwrap().is_empty());
    w.say("c", "user", "Open again: beluga.");
    w.sync();
    assert_eq!(w.find("beluga").len(), 1);
    // What was said while it was private stays out.
    assert!(w.find("narwhal").is_empty());
}
