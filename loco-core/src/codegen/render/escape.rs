//! Escaping for string literals embedded in generated C++ source.
//!
//! EXRAIL string arguments (route/automation descriptions, `PRINT`/
//! `SERIAL`/`BROADCAST` text, roster names, etc.) originate from
//! arbitrary user-supplied Rail source text and are interpolated
//! directly into `"..."`-quoted C string literals in the rendered
//! `myAutomation.h`. Without escaping, a value containing `"` or `\`
//! breaks out of the literal (and, combined with EXRAIL opcodes like
//! `STEALTH`/`ZTEST`, is a potential C++ injection surface — see
//! QUIRKS.md) — this must be applied to every user string before it is
//! written between quotes.

/// Escapes `s` for safe embedding inside a double-quoted C/C++ string
/// literal. Does **not** add the surrounding quotes — callers wrap the
/// result in `"..."` themselves.
///
/// Escapes: backslash, double-quote, newline, carriage return, and tab.
/// Other C0 control characters are escaped via `\xNN` hex sequences,
/// since a raw control byte inside a string literal is undefined/
/// non-portable across C++ compilers and could itself be used to
/// smuggle unexpected bytes into the generated header.
#[must_use]
pub(super) fn escape_c_string(s: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::escape_c_string;

    #[test]
    fn escapes_backslash_and_quote() {
        assert_eq!(escape_c_string(r#"say "hi"\now"#), r#"say \"hi\"\\now"#);
    }

    #[test]
    fn escapes_newline_cr_tab() {
        assert_eq!(escape_c_string("a\nb\rc\td"), "a\\nb\\rc\\td");
    }

    #[test]
    fn passes_through_plain_text() {
        assert_eq!(escape_c_string("Down Main"), "Down Main");
    }

    #[test]
    fn escapes_other_control_chars() {
        assert_eq!(escape_c_string("a\u{0007}b"), "a\\x07b");
    }
}
