// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part of Claude Code's CLAUDE.md that belongs to Antimatter. Everything around it is the user's.

const START: &str = "<!-- antimatter:start";
const END: &str = "<!-- antimatter:end -->";
const BLOCK: &str = include_str!("../skill/CLAUDE.md");

/// The text before and after the block. The end is looked for first, and then the nearest start before
/// it: a marker that lost its partner never takes the user's text with it.
fn around(text: &str) -> Option<(&str, &str)> {
    let end = text.rfind(END)?;
    let start = text.get(..end)?.rfind(START)?;
    Some((text.get(..start)?, text.get(end + END.len()..)?))
}

/// The file with the current block in it: in the place of an old one, otherwise at the end.
pub(crate) fn with_block(text: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = BLOCK.trim_end().replace("\r\n", "\n").replace('\n', newline);
    if let Some((before, after)) = around(text) {
        return format!("{before}{block}{after}");
    }
    let gap = match text {
        "" => "",
        _ if text.ends_with('\n') => newline,
        _ => &newline.repeat(2),
    };
    format!("{text}{gap}{block}{newline}")
}

/// The file as it was without the block; `None` when there is no block.
pub(crate) fn without_block(text: &str) -> Option<String> {
    fn less_a_line(text: &str) -> &str {
        text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).unwrap_or(text)
    }
    let (before, after) = around(text)?;
    let after = after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after);
    // The empty line above came with the block. A line of text keeps its own end.
    let shorter = less_a_line(before);
    let before = if shorter.is_empty() || shorter.ends_with('\n') { shorter } else { before };
    Some(format!("{before}{after}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_added_once_and_leaves_no_trace() {
        for text in ["", "# Mine\n", "# Mine\r\n\r\n- rule\r\n", "one\n\n\n"] {
            let once = with_block(text);
            assert_eq!(with_block(&once), once);
            assert!(once.starts_with(text));
            assert_eq!(once.contains("\r\n"), text.contains("\r\n"));
            assert_eq!(without_block(&once).unwrap(), text, "{text:?}");
        }
        assert_eq!(without_block(&with_block("no end of line")).unwrap(), "no end of line\n");
        assert_eq!(without_block("# Mine\n"), None);
    }

    #[test]
    fn an_old_block_is_replaced_where_it_stands() {
        let old = format!("above\n\n{START} old -->\nold text\n{END}\n\nbelow\n");
        let new = with_block(&old);
        assert!(new.starts_with("above\n\n<!-- antimatter:start (") && new.ends_with(&format!("{END}\n\nbelow\n")));
        assert!(!new.contains("old text"));
        assert_eq!(without_block(&new).unwrap(), "above\n\nbelow\n");
    }

    #[test]
    fn a_marker_without_its_partner_never_swallows_text() {
        for broken in [format!("{START} -->\nmine\n"), format!("mine\n{END}\n"), format!("{END}\nmine\n{START} -->\n")]
        {
            let new = with_block(&broken);
            assert!(new.starts_with(&broken), "{new}");
            assert_eq!(with_block(&new), new);
            assert_eq!(without_block(&new).unwrap(), broken);
        }
    }
}
