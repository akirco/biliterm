//! Text hygiene and URL helpers at the ingestion boundary.
//!
//! These are pure functions with no OpenTUI or network types. They keep
//! untrusted titles, names, and bodies safe for the terminal and normalize
//! cover URLs; display formatting (clipping, counts, clocks, dates) lives in
//! `ui::format`.

/// Strip Bilibili's light markup and trim the result. Control characters are
/// removed too: titles, names and comments come from other users, and an
/// escape sequence must never reach the terminal.
pub(crate) fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => {}
            _ if ch.is_control() && ch != '\n' && ch != '\t' => {}
            _ => out.push(ch),
        }
    }
    let start = out.len() - out.trim_start().len();
    let end = out.trim_end().len();
    out.truncate(end);
    if start > 0 && !out.is_empty() {
        out.drain(..start);
    }
    out
}

/// Remove control characters that could drive the terminal, keeping the
/// newline and tab that text fields use. For text that does not go through
/// [`clean`] (message bodies).
pub(crate) fn strip_control(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if !ch.is_control() || ch == '\n' || ch == '\t' {
            out.push(ch);
        }
    }
    out
}

/// Read a `MM:SS` or `HH:MM:SS` card label into seconds at ingestion, so the
/// model keeps raw durations.
pub(crate) fn parse_clock(text: &str) -> u64 {
    let mut seconds = 0u64;
    for part in text.trim().split(':') {
        let Ok(value) = part.parse::<u64>() else {
            return 0;
        };
        seconds = seconds.saturating_mul(60).saturating_add(value);
    }
    seconds
}

/// Bilibili's image CDN accepts a resize/format suffix. Ask for a smaller
/// WebP than the original cover to reduce download and decoded-image memory.
pub(crate) fn normalize_pic(url: &str) -> String {
    const SUFFIX: &str = "@480w_270h_1c.webp";
    let (prefix, rest) = if let Some(rest) = url.strip_prefix("//") {
        ("https://", rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        ("https://", rest)
    } else {
        ("", url)
    };
    let resize = !rest.contains('@') && !rest.contains('?') && rest.contains("hdslb.com");
    let mut out =
        String::with_capacity(prefix.len() + rest.len() + if resize { SUFFIX.len() } else { 0 });
    out.push_str(prefix);
    out.push_str(rest);
    if resize {
        out.push_str(SUFFIX);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_stripped_from_titles() {
        assert_eq!(clean("<b>标题</b>"), "标题");
        assert_eq!(clean("  空格  "), "空格");
    }

    #[test]
    fn control_characters_never_reach_the_terminal() {
        // An escape sequence from a title or comment is dropped; the plain
        // text around it stays. Newlines and tabs are kept for text fields.
        assert_eq!(clean("a\u{1b}[31mred"), "a[31mred");
        assert_eq!(clean("行\n下一行"), "行\n下一行");
        assert_eq!(strip_control("x\u{7}y"), "xy");
    }

    #[test]
    fn covers_are_upgraded_to_https_and_resized() {
        assert_eq!(
            normalize_pic("//i0.hdslb.com/x.jpg"),
            "https://i0.hdslb.com/x.jpg@480w_270h_1c.webp"
        );
        assert_eq!(
            normalize_pic("https://i0.hdslb.com/x.jpg@100w"),
            "https://i0.hdslb.com/x.jpg@100w"
        );
    }

    #[test]
    fn a_card_label_becomes_seconds() {
        assert_eq!(parse_clock("12:34"), 754);
        assert_eq!(parse_clock("00:07"), 7);
        assert_eq!(parse_clock("125:03"), 7503);
        assert_eq!(parse_clock("1:02:03"), 3723);
    }

    #[test]
    fn a_missing_or_odd_label_is_zero() {
        assert_eq!(parse_clock(""), 0);
        assert_eq!(parse_clock("12:xx"), 0);
        assert_eq!(parse_clock("-"), 0);
    }
}
