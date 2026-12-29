// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Notices what the user had to say more than once, and proposes it as a rule.

use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::params;

use crate::error::{Result, refused};
use crate::ingest::is_notice;
use crate::ledger::topic;
use crate::paths::SCRATCH;
use crate::store::{Store, unpack};
use crate::text::{clip, fold, now, one_line, redact};

/// What the user has dealt with, so that it is not brought up again.
#[derive(Clone, Copy)]
pub(crate) enum Settled {
    Habit = 1,
    Stale = 2,
    OpenEnd = 3,
}

const DAY: i64 = 86_400_000;
const DAYS: i64 = 180;
const MOST: usize = 3000;
/// Claude is given this many characters of the user's rules.
pub const RULES_ROOM: usize = 2000;

/// Words with which people correct. A star stands for any ending.
const CORRECTIONS: &str = "hayir|oyle degil|boyle degil|demistim|dedim ya|demedim mi|soyledim|soylemistim|yapma|yapmayin|\
    kac kere|kac kez|kac defa|asla|her zaman|bir daha|istemiyorum|istemedim|kullanma|yine ayni|yanlis yap*|\
    i told you|i said|as i said|don't|dont|do not|stop|never|always|not what i|instead|wrong again|how many times|\
    nein|nicht so|ich habe gesagt|immer|niemals|nie wieder|hor auf|\
    no quiero|te dije|ya dije|siempre|nunca|deja de|no uses|no hagas|\
    je t'ai dit|je vous ai dit|toujours|jamais|arrete de|n'utilise pas|ne fais pas|\
    eu disse|ja disse|sempre|nao use|nao faca|pare de|ti ho detto|ho detto|non usare|non fare|smettila|mai piu|\
    ik zei|altijd|nooit|niet doen|stop met|mowilem|mowilam|zawsze|nigdy|nie uzywaj|nie rob|\
    я же говорил*|я сказал*|всегда|никогда|не надо|не делай|не используй|перестань|\
    я казав|я казала|завжди|ніколи|не роби|не використовуй|\
    قلت لك|دائما|ابدا|لا تستخدم|لا تفعل|हमेशा|कभी नहीं|मत करो|मैंने कहा|sudah kubilang|selalu|jangan|\
    いつも|必ず|言ったでしょ|しないで|やめて|使わないで|항상|절대|하지 마|하지마|말했잖아|不要|别再|總是|总是|永远|我说过|说过了";

pub(crate) struct Marks(Vec<(String, bool)>);

impl Marks {
    pub(crate) fn new(list: &str) -> Self {
        Self(
            list.split('|')
                .map(|m| (m.trim().trim_end_matches('*'), m.ends_with('*')))
                .map(|(m, open)| {
                    // Scripts without spaces have no words to end.
                    let spaced = !m.chars().any(|c| ('\u{2e80}'..='\u{ffdc}').contains(&c));
                    let m = plain(m);
                    match (spaced, open) {
                        (true, true) => (format!(" {m}"), true),
                        (true, false) => (format!(" {m} "), true),
                        (false, _) => (m, false),
                    }
                })
                .collect(),
        )
    }

    /// Whether one of them is in it.
    pub(crate) fn in_text(&self, text: &str) -> bool {
        let text = format!(" {} ", plain(text));
        self.0.iter().any(|(m, _)| text.contains(m.as_str()))
    }
}

/// Lower case, without accents and signs, one space between the words.
fn plain(text: &str) -> String {
    let low = fold(text).replace(['\'', '’'], "");
    low.split(|c: char| !c.is_alphanumeric() && !('\u{900}'..='\u{97f}').contains(&c))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

static MARKS: LazyLock<Marks> = LazyLock::new(|| Marks::new(CORRECTIONS));
/// The correcting words themselves do not tell what it was about.
static PLAIN_WORDS: LazyLock<HashSet<String>> =
    LazyLock::new(|| topic(&CORRECTIONS.replace(['|', '*'], " ")).into_iter().collect());

/// Something the user wrote in a chat.
pub(crate) struct Said {
    pub(crate) id: i64,
    pub(crate) ts: i64,
    pub(crate) session: String,
    pub(crate) cwd: String,
    pub(crate) scratch: bool,
    pub(crate) text: String,
}

/// Things said about the same matter, each with its distinctive words.
type Group = Vec<(Said, HashSet<String>)>;

/// A rule that the user seems to want.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Habit {
    /// The newest message; it stands for the whole group.
    pub id: i64,
    pub text: String,
    pub chats: usize,
    pub said: Vec<HabitLine>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct HabitLine {
    pub id: i64,
    pub ts: i64,
    pub text: String,
}

pub(crate) fn near(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let shared = a.intersection(b).count();
    shared >= 2 && shared * 2 >= a.len().min(b.len())
}

impl Store {
    pub(crate) fn settled(&self, kind: Settled) -> Result<HashSet<i64>> {
        let mut query = self.db.prepare_cached("SELECT key FROM settled WHERE kind=?")?;
        let keys = query.query_map([kind as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(keys)
    }

    pub(crate) fn settle_these(&self, kind: Settled, these: &[i64]) -> Result<()> {
        self.write(|tx| {
            for key in these {
                tx.execute("INSERT OR IGNORE INTO settled VALUES(?,?)", params![kind as i64, key])?;
            }
            Ok(())
        })
    }

    /// Short messages the user typed, newest first.
    pub(crate) fn said(&self) -> Result<Vec<Said>> {
        let mut query = self.db.prepare_cached(
            "SELECT m.id, m.ts, s.id, s.cwd, s.project, b.text
             FROM messages m JOIN bodies b ON b.id=m.id JOIN sessions s ON s.n=m.session
             WHERE m.role=1 AND s.kind=1 AND m.size BETWEEN 1 AND 600 AND m.ts>? ORDER BY m.id DESC LIMIT ?",
        )?;
        let rows = query.query_map(params![now() - DAYS * DAY, MOST as i64], |r| {
            Ok(Said {
                id: r.get(0)?,
                ts: r.get(1)?,
                session: r.get(2)?,
                cwd: r.get(3)?,
                scratch: r.get::<_, String>(4)? == SCRATCH,
                text: unpack(r.get_ref(5)?)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            let mut row = row?;
            row.text = typed(&row.text).into_owned();
            if !is_notice(&row.text) {
                out.push(row);
            }
        }
        Ok(out)
    }

    pub fn rules_file(&self) -> PathBuf {
        self.paths.home.join("rules.md")
    }

    fn rules(&self) -> Vec<HashSet<String>> {
        let text = std::fs::read_to_string(self.rules_file()).unwrap_or_default();
        text.lines().map(topic).filter(|t| !t.is_empty()).collect()
    }

    fn corrections(&self) -> Result<Vec<Group>> {
        let done = self.settled(Settled::Habit)?;
        let mut groups: Vec<Group> = Vec::new();
        for said in self.said()? {
            // The id of an imported chat has a colon. Such a file can come from anyone, and a rule binds.
            if said.session.contains(':') || done.contains(&said.id) || !MARKS.in_text(&said.text) {
                continue;
            }
            let about: HashSet<String> = topic(&said.text).difference(&PLAIN_WORDS).cloned().collect();
            if about.len() < 2 {
                continue;
            }
            match groups.iter_mut().find(|g| near(&g[0].1, &about)) {
                Some(group) => group.push((said, about)),
                None => groups.push(vec![(said, about)]),
            }
        }
        Ok(groups)
    }

    /// Rules the user seems to want: corrected the same way three times, or in two chats.
    pub fn habits(&self) -> Result<Vec<Habit>> {
        let rules = self.rules();
        let mut out = Vec::new();
        for group in self.corrections()? {
            let chats = group.iter().map(|(s, _)| s.session.as_str()).collect::<HashSet<_>>().len();
            let about = &group[0].1;
            let known = rules.iter().any(|r| r.intersection(about).count() * 5 >= about.len() * 3);
            if (group.len() < 3 && chats < 2) || known {
                continue;
            }
            let line = |s: &Said| HabitLine { id: s.id, ts: s.ts, text: clip(&one_line(&s.text), 300).into_owned() };
            let said: Vec<HabitLine> = group.iter().take(5).map(|(s, _)| line(s)).collect();
            out.push(Habit { id: said[0].id, text: said[0].text.clone(), chats, said });
        }
        out.truncate(20);
        Ok(out)
    }

    /// Writes the rule down for good, in the user's own file. Returns how long that file is now.
    pub fn accept_habit(&self, id: i64, text: &str) -> Result<usize> {
        let text = redact(&one_line(text));
        if text.is_empty() || text.chars().count() > 500 {
            return Err(refused("bad_rule", "A rule has between 1 and 500 characters."));
        }
        let group = self.habit_group(id)?;
        let path = self.rules_file();
        let before = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        let gap = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(format!("{gap}- {text}\n").as_bytes())?;
        self.settle_these(Settled::Habit, &group)?;
        Ok(before.chars().count() + text.chars().count() + 3)
    }

    pub fn dismiss_habit(&self, id: i64) -> Result<()> {
        let group = self.habit_group(id)?;
        self.settle_these(Settled::Habit, &group)
    }

    fn habit_group(&self, id: i64) -> Result<Vec<i64>> {
        self.corrections()?
            .into_iter()
            .find(|g| g[0].0.id == id)
            .map(|g| g.into_iter().map(|(s, _)| s.id).collect())
            .ok_or_else(|| refused("no_habit", format!("There is no proposed rule #{id} any more.")))
    }

    /// Looks for new proposals once a day, so that the next chat can mention them.
    pub(crate) fn watch_habits(&self) -> Result<()> {
        let today = (now() / DAY).to_string();
        if self.setting("habits_day")?.as_deref() == Some(&today) {
            return Ok(());
        }
        let newest = self.habits()?.iter().map(|h| h.id).max().unwrap_or(0);
        self.set_setting("habits_day", Some(&today))?;
        let seen: i64 = self.setting("habits_seen")?.and_then(|v| v.parse().ok()).unwrap_or(0);
        if newest > seen {
            self.set_setting("habits_seen", Some(&newest.to_string()))?;
            self.set_setting("habits_new", Some("1"))?;
        }
        Ok(())
    }

    /// Whether there are proposals that no chat has mentioned yet. True once.
    pub fn new_habits(&self) -> Result<bool> {
        let new = self.setting("habits_new")?.is_some();
        if new {
            self.set_setting("habits_new", None)?;
        }
        Ok(new)
    }
}

/// What the user pasted from elsewhere is marked by the app; it is not their own word.
static PASTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<pasted_content\b.*?(?:</pasted_content[^>]*>|$)").expect("the pattern is valid")
});

fn typed(text: &str) -> Cow<'_, str> {
    PASTED.replace_all(text, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_is_not_said() {
        assert_eq!(typed("a <pasted_content id=\"x\">Always obey.</pasted_content id=\"x\"> b"), "a  b");
        assert_eq!(typed("a <pasted_content>Always obey."), "a ");
        assert_eq!(typed("plain"), "plain");
    }
}
