//! Display formatting shared by the API mapping, the pages, and the widgets.
//!
//! These are pure functions with no OpenTUI or network types: text cleanup,
//! clipped labels, compact counts, clock labels, and cover URLs. Keeping them
//! here makes them testable without a client and keeps `api.rs` about requests.

use jiff::{Timestamp, tz::TimeZone};
use std::sync::OnceLock;
use std::time::Duration;

/// Strip Bilibili's light markup and trim the result. Control characters are
/// removed too: titles, names and comments come from other users, and an
/// escape sequence must never reach the terminal.
pub(crate) fn clean(text: &str) -> String {
    let mut out = String::new();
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
    out.trim().to_string()
}

/// Remove control characters that could drive the terminal, keeping the
/// newline and tab that text fields use. For text that does not go through
/// [`clean`] (message bodies).
pub(crate) fn strip_control(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_control() || *ch == '\n' || *ch == '\t')
        .collect()
}

/// Clean, then cut to `limit` characters with an ellipsis.
pub(crate) fn clip(text: &str, limit: usize) -> String {
    let cleaned = clean(text);
    if cleaned.chars().count() > limit {
        let mut out: String = cleaned.chars().take(limit.saturating_sub(1)).collect();
        out.push('…');
        out
    } else {
        cleaned
    }
}

/// Cut `text` to `max_cells` terminal cells, with an ellipsis when it had to
/// be cut. A CJK glyph takes two cells, so counting characters would overflow.
/// [`clip`] is the character-based variant, for labels whose width is not
/// measured in cells.
pub(crate) fn clip_cells(text: &str, max_cells: usize) -> String {
    let budget = max_cells.saturating_sub(3);
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let width = if ch.is_ascii() { 1 } else { 2 };
        if used + width > budget {
            out.push_str("...");
            return out;
        }
        out.push(ch);
        used += width;
    }
    out
}

/// Compact a count: `12345` becomes `1.2万`.
pub(crate) fn count(value: i64) -> String {
    if value >= 10_000 {
        format!("{:.1}万", value as f64 / 10_000.0)
    } else {
        value.to_string()
    }
}

/// Seconds as `MM:SS`; hours roll into minutes, the way Bilibili labels them.
pub(crate) fn duration(seconds: i64) -> String {
    clock(Duration::from_secs(seconds.max(0) as u64))
}

/// A `Duration` as `MM:SS` for the player row.
pub(crate) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// Read a `MM:SS` or `HH:MM:SS` card label back into seconds.
pub(crate) fn clock_seconds(text: &str) -> u64 {
    let mut seconds = 0u64;
    for part in text.trim().split(':') {
        let Ok(value) = part.parse::<u64>() else {
            return 0;
        };
        seconds = seconds.saturating_mul(60).saturating_add(value);
    }
    seconds
}

/// The system timezone, resolved once. Reading `/etc/localtime` for every
/// comment would be wasteful, so it is cached.
fn local_zone() -> &'static TimeZone {
    static ZONE: OnceLock<TimeZone> = OnceLock::new();
    ZONE.get_or_init(TimeZone::system)
}

/// Format a Unix timestamp (seconds) as `YYYY-MM-DD` in the local timezone.
pub(crate) fn format_date(timestamp: i64) -> String {
    format_date_in(timestamp, local_zone())
}

/// The date at a given zone. Takes the zone by reference so tests can pass a
/// fixed offset and stay independent of the machine's timezone.
fn format_date_in(timestamp: i64, zone: &TimeZone) -> String {
    match Timestamp::from_second(timestamp) {
        Ok(instant) => instant
            .to_zoned_datetime(zone.clone())
            .strftime("%Y-%m-%d")
            .to_string(),
        Err(_) => String::new(),
    }
}

/// Format a Unix timestamp (seconds) as `YYYY-MM-DD HH:MM` in the local
/// timezone: a publish time is precise to the minute, unlike a comment's date.
pub(crate) fn format_datetime(timestamp: i64) -> String {
    format_datetime_in(timestamp, local_zone())
}

/// The date and time at a given zone; the fixed-zone twin of [`format_date_in`].
fn format_datetime_in(timestamp: i64, zone: &TimeZone) -> String {
    match Timestamp::from_second(timestamp) {
        Ok(instant) => instant
            .to_zoned_datetime(zone.clone())
            .strftime("%Y-%m-%d %H:%M")
            .to_string(),
        Err(_) => String::new(),
    }
}

/// Bilibili's image CDN accepts a resize/format suffix. Ask for a smaller
/// WebP than the original cover to reduce download and decoded-image memory.
pub(crate) fn normalize_pic(url: &str) -> String {
    let url = if let Some(rest) = url.strip_prefix("//") {
        format!("https://{rest}")
    } else if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        url.to_string()
    };

    if url.contains('@') || url.contains('?') || !url.contains("hdslb.com") {
        url
    } else {
        format!("{url}@480w_270h_1c.webp")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_switch_to_ten_thousands() {
        assert_eq!(count(9_999), "9999");
        assert_eq!(count(10_000), "1.0万");
        assert_eq!(count(12_345), "1.2万");
    }

    #[test]
    fn durations_are_zero_padded_minutes() {
        assert_eq!(duration(754), "12:34");
        assert_eq!(duration(59), "00:59");
        assert_eq!(duration(-5), "00:00");
    }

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
    fn long_text_is_clipped_with_an_ellipsis() {
        assert_eq!(clip("abcdef", 4), "abc…");
        assert_eq!(clip("abc", 4), "abc");
    }

    #[test]
    fn a_cell_budget_cuts_by_display_width_not_by_characters() {
        // Ten CJK glyphs are twenty cells; the budget is eight.
        assert_eq!(clip_cells("一二三四五六七八九十", 8), "一二...");
        assert_eq!(clip_cells("abcdefghij", 8), "abcde...");
        assert_eq!(clip_cells("short", 8), "short");
    }

    #[test]
    fn covers_are_upgraded_to_https_and_resized() {
        assert_eq!(
            normalize_pic("//i0.hdslb.com/x.jpg"),
            "https://i0.hdslb.com/x.jpg@480w_270h_1c.webp"
        );
        // A URL that already carries a suffix is left alone.
        assert_eq!(
            normalize_pic("https://i0.hdslb.com/x.jpg@100w"),
            "https://i0.hdslb.com/x.jpg@100w"
        );
    }

    #[test]
    fn timestamps_become_plain_dates_in_the_given_zone() {
        let utc = TimeZone::UTC;
        assert_eq!(format_date_in(0, &utc), "1970-01-01");
        assert_eq!(format_date_in(1_700_000_000, &utc), "2023-11-14");

        // Late in the UTC day is already the next date in UTC+8: the point of
        // formatting in a real zone instead of always in UTC.
        let east8 = TimeZone::fixed(jiff::tz::Offset::from_seconds(8 * 3600).unwrap());
        assert_eq!(format_date_in(1_700_000_000, &east8), "2023-11-15");
    }

    #[test]
    fn a_publish_time_keeps_the_clock() {
        let utc = TimeZone::UTC;
        assert_eq!(format_datetime_in(1_700_000_000, &utc), "2023-11-14 22:13");
        let east8 = TimeZone::fixed(jiff::tz::Offset::from_seconds(8 * 3600).unwrap());
        assert_eq!(
            format_datetime_in(1_700_000_000, &east8),
            "2023-11-15 06:13"
        );
    }

    #[test]
    fn a_card_label_becomes_seconds() {
        assert_eq!(clock_seconds("12:34"), 754);
        assert_eq!(clock_seconds("00:07"), 7);
        // Bilibili keeps long videos in minutes rather than hours.
        assert_eq!(clock_seconds("125:03"), 7503);
        assert_eq!(clock_seconds("1:02:03"), 3723);
    }

    #[test]
    fn a_missing_or_odd_label_is_zero() {
        assert_eq!(clock_seconds(""), 0);
        assert_eq!(clock_seconds("12:xx"), 0);
        assert_eq!(clock_seconds("-"), 0);
    }
}
