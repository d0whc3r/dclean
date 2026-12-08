//! The filter for text from rule files, packages, and file names before a terminal shows it.

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';
/// The C1 String Terminator.
const ST: char = '\u{9c}';

/// `text` without escape sequences and without C0 and C1 control characters, except tab and
/// newline, so a rule or a file name cannot move the cursor or change the terminal.
pub fn clean_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\t' || c == '\n' || !c.is_control() {
            out.push(c);
            continue;
        }
        if c != ESC {
            continue;
        }
        // A control character after ESC stays for the next turn of the loop.
        let Some(kind) = chars.next_if(|c| !c.is_control()) else {
            continue;
        };
        match kind {
            // CSI: parameter and intermediate bytes, then one final byte.
            '[' => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            // OSC, DCS, SOS, PM, and APC: a string up to BEL or ST.
            ']' | 'P' | 'X' | '^' | '_' => {
                while let Some(c) = chars.next() {
                    if c == BEL || c == ST {
                        break;
                    }
                    if c == ESC && chars.next_if_eq(&'\\').is_some() {
                        break;
                    }
                }
            }
            // A two-character sequence, such as `ESC c`.
            _ => {}
        }
    }
    out
}

/// [`clean_text`] with each tab and newline as `?`, for text that must stay on one row.
pub fn clean_line(text: &str) -> String {
    clean_text(text).replace(['\t', '\n'], "?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_clean_removes_csi_and_osc_sequences() {
        assert_eq!(clean_text("a\u{1b}[31;1mb\u{1b}[0m"), "ab");
        assert_eq!(clean_text("a\u{1b}]0;title\u{7}b"), "ab");
        assert_eq!(clean_text("a\u{1b}]8;;https://x\u{1b}\\b"), "ab");
        assert_eq!(clean_text("a\u{1b}cb\u{1b}"), "ab");
        assert_eq!(clean_text("a\u{1b}\nb"), "a\nb");
    }

    #[test]
    fn text_clean_removes_c0_and_c1_controls_but_keeps_tab_and_newline() {
        assert_eq!(clean_text("a\rb\u{7}c\u{7f}d\u{9b}2Je"), "abcd2Je");
        assert_eq!(clean_text("a\tb\nc"), "a\tb\nc");
    }

    #[test]
    fn text_clean_line_replaces_tab_and_newline() {
        assert_eq!(clean_line("a\tb\nc\u{1b}[31m"), "a?b?c");
    }

    #[test]
    fn text_clean_keeps_unicode_text() {
        assert_eq!(
            clean_text("caf\u{e9} \u{65e5}\u{672c}"),
            "caf\u{e9} \u{65e5}\u{672c}"
        );
    }
}
