// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Work that was put off and never taken up again.

use std::collections::HashSet;
use std::sync::LazyLock;

use rusqlite::params;

use crate::error::{Result, refused};
use crate::habits::{Marks, Settled};
use crate::ingest::stable_hash;
use crate::paths::SCRATCH;
use crate::store::{Store, unpack};
use crate::text::{clip, fold, now, one_line};

const DAYS: i64 = 180;
const MOST: usize = 200;

/// Words with which people put work off. A star stands for any ending.
const LATER: &str = "sonra yap*|sonra bak*|sonra ekle*|sonra hallet*|sonra hallederiz|sonra duzelt*|sonra devam*|\
    daha sonra|sonraya birak*|sonraya kalsin|ileride yap*|ileride ekle*|simdilik kalsin|simdilik dursun|unutma*|hatirlat*|\
    do it later|do this later|do that later|later on|for later|fix it later|come back to|next time|leave it for now|\
    remind me|dont forget|todo|to do list|spater mach*|machen wir spater|nicht vergessen|erinnere mich|\
    lo hacemos luego|mas tarde|mas adelante|no olvides|recuerdame|on fera plus tard|plus tard|noublie pas|rappelle moi|\
    mais tarde|depois fazemos|nao esqueca|lembre me|piu tardi|non dimenticare|ricordami|later doen|niet vergeten|\
    pozniej|nie zapomnij|przypomnij|сделаем позже|потом сделаем|не забудь|напомни|зробимо пізніше|не забудь|нагадай|\
    لاحقا|لا تنس|ذكرني|बाद में|याद दिला|nanti saja|jangan lupa|ingatkan|後でやる|あとで|忘れないで|나중에|잊지 마|以后再|稍后|别忘了|提醒我";

/// Headings in a brain under which open work stands.
const HEADINGS: [&str; 30] = [
    "next step",
    "next",
    "todo",
    "to do",
    "open",
    "pending",
    "remaining",
    "siradaki",
    "sonraki adim",
    "yapilacak",
    "acik",
    "kalan",
    "bekleyen",
    "yarim",
    "nachste",
    "offen",
    "siguiente",
    "pendiente",
    "prochaine",
    "a faire",
    "proximo",
    "prossimo",
    "da fare",
    "volgende",
    "nastepn",
    "следующ",
    "осталось",
    "наступн",
    "下一步",
    "次の",
];

static MARKS: LazyLock<Marks> = LazyLock::new(|| Marks::new(LATER));

#[derive(Clone, Debug, serde::Serialize)]
pub struct OpenEnd {
    pub key: String,
    /// The message or brain it comes from.
    pub id: i64,
    pub ts: i64,
    pub cwd: String,
    pub scratch: bool,
    pub text: String,
    /// From a brain, not from something the user said.
    pub planned: bool,
}

/// The open points of a brain.
fn open_points(brain: &str) -> Vec<&str> {
    let (mut under, mut out) = (false, Vec::new());
    for line in brain.lines() {
        let line = line.trim();
        let bare = line.trim_start_matches(['#', '*', '-', ' ']);
        let point = line.strip_prefix(['-', '*', '•']).map(str::trim_start);
        let is_heading = line.starts_with('#') || line.starts_with("**") || (point.is_none() && line.contains(':'));
        if is_heading {
            let low = fold(bare);
            under = HEADINGS.iter().any(|h| low.starts_with(h));
            // "Next step: write the tests" says it on one line.
            let after = bare.split_once(':').map(|(_, a)| a.trim_matches([' ', '*'])).unwrap_or_default();
            if under && after.chars().count() > 5 {
                out.push(after);
            }
            continue;
        }
        let Some(point) = point else { continue };
        if let Some(open) = point.strip_prefix("[ ]") {
            out.push(open.trim());
        } else if under && !point.starts_with("[x]") && !point.starts_with("[X]") {
            out.push(point);
        }
    }
    out.retain(|p| p.chars().count() > 5);
    out
}

/// The sentences in which something was put off.
fn put_off(text: &str) -> Vec<&str> {
    let ends = |c: char| matches!(c, '\n' | '.' | '!' | '?' | ';' | '。' | '！' | '？');
    text.split(ends).map(str::trim).filter(|s| s.chars().count() > 12 && MARKS.in_text(s)).collect()
}

impl Store {
    /// Work that was put off, newest first.
    pub fn open_ends(&self) -> Result<Vec<OpenEnd>> {
        let done = self.settled(Settled::OpenEnd)?;
        let (mut seen, mut out) = (HashSet::new(), Vec::new());
        let mut add = |id, ts, session: &str, cwd: &str, scratch, line: &str, planned| {
            let text = clip(&one_line(line), 300).into_owned();
            // A brain gets a new number each time it is written, so the words count.
            let key = stable_hash(format!("{session}\0{}", fold(&text)).as_bytes());
            if !done.contains(&key) && seen.insert(key) {
                out.push(OpenEnd { key: key.to_string(), id, ts, cwd: cwd.to_owned(), scratch, text, planned });
            }
        };
        let mut query = self.db.prepare_cached(
            "SELECT m.id, m.ts, s.id, s.cwd, s.project, b.text
             FROM messages m JOIN bodies b ON b.id=m.id JOIN sessions s ON s.n=m.session
             WHERE m.role=7 AND m.size>0 AND m.ts>? ORDER BY m.id DESC LIMIT 500",
        )?;
        let mut rows = query.query(params![now() - DAYS * 86_400_000])?;
        while let Some(r) = rows.next()? {
            let (session, cwd, project): (String, String, String) = (r.get(2)?, r.get(3)?, r.get(4)?);
            let text = unpack(r.get_ref(5)?)?;
            for line in open_points(&text) {
                add(r.get(0)?, r.get(1)?, &session, &cwd, project == SCRATCH, line, true);
            }
        }
        for said in self.said()? {
            for line in put_off(&said.text) {
                add(said.id, said.ts, &said.session, &said.cwd, said.scratch, line, false);
            }
        }
        out.sort_by_key(|o| std::cmp::Reverse((o.ts, o.id)));
        out.truncate(MOST);
        Ok(out)
    }

    /// Ticks it off: done, or not wanted any more.
    pub fn close_end(&self, key: &str) -> Result<()> {
        let key = key.parse().map_err(|_| refused("bad_key", "That is not one of the listed entries."))?;
        self.settle_these(Settled::OpenEnd, &[key])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_points_are_told_from_the_rest() {
        let brain = "## Goal\n- build the thing\n## Next step\n- write the parser\n- [x] read the file\n\
                     ## State\n- [ ] try it on Linux\n- all is well\nSıradaki adım: belgeyi düzelt";
        assert_eq!(open_points(brain), ["write the parser", "try it on Linux", "belgeyi düzelt"]);
        assert_eq!(put_off("Bunu sonra yaparız dedim. Şimdi şunu yaz."), ["Bunu sonra yaparız dedim"]);
        assert_eq!(put_off("これはあとで直しましょう、お願いします。"), ["これはあとで直しましょう、お願いします"]);
        assert!(put_off("The later version is the better one, translate it.").is_empty());
    }
}
