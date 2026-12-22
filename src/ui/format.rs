//! Display formatting for the view: clipped labels, compact counts, clock
//! labels, and dates. These are pure functions; the model keeps raw values and
//! only the view turns them into text.

use jiff::{Timestamp, tz::TimeZone};
use std::sync::OnceLock;
use std::time::Duration;

/// Clean, then cut to `limit` characters with an ellipsis.
pub(crate) fn clip(text: &str, limit: usize) -> String {
    let cleaned = crate::format::clean(text);
    if cleaned.chars().count() > limit {
        let mut out = String::with_capacity(limit.saturating_add(2));
        for ch in cleaned.chars().take(limit.saturating_sub(1)) {
            out.push(ch);
        }
        out.push('…');
        out
    } else {
        cleaned
    }
}

/// Cut `text` to `max_cells` terminal cells, with an ellipsis when it had to
/// be cut. A CJK glyph takes two cells, so counting characters would overflow.
pub(crate) fn clip_cells(text: &str, max_cells: usize) -> String {
    let budget = max_cells.saturating_sub(3);
    let mut out = String::with_capacity(max_cells.saturating_mul(2).saturating_add(3));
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
    fn long_text_is_clipped_with_an_ellipsis() {
        assert_eq!(clip("abcdef", 4), "abc…");
        assert_eq!(clip("abc", 4), "abc");
    }

    #[test]
    fn a_cell_budget_cuts_by_display_width_not_by_characters() {
        assert_eq!(clip_cells("一二三四五六七八九十", 8), "一二...");
        assert_eq!(clip_cells("abcdefghij", 8), "abcde...");
        assert_eq!(clip_cells("short", 8), "short");
    }

    #[test]
    fn timestamps_become_plain_dates_in_the_given_zone() {
        let utc = TimeZone::UTC;
        assert_eq!(format_date_in(0, &utc), "1970-01-01");
        assert_eq!(format_date_in(1_700_000_000, &utc), "2023-11-14");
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
}
