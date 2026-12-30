// SPDX-License-Identifier: GPL-3.0-only
//! Times in a place's own time zone (GLib's time zones, from the phone's tzdata), and how they're
//! written: 24 or 12 hours, weekday and month names in the app's language.

use gtk::glib;

use crate::i18n::t;

pub fn now() -> i64 {
    glib::real_time() / 1_000_000
}

/// A place's time zone. Falls back to a fixed offset when the name is unknown.
#[derive(Clone)]
pub struct Zone(glib::TimeZone);

impl Zone {
    pub fn local() -> Zone {
        Zone(glib::TimeZone::local())
    }
    pub fn at(&self, t: i64) -> Option<glib::DateTime> {
        glib::DateTime::from_unix_utc(t).ok()?.to_timezone(&self.0).ok()
    }
    /// (year, month, day, hour, minute, weekday 1 = Monday).
    pub fn parts(&self, t: i64) -> (i32, i32, i32, i32, i32, i32) {
        match self.at(t) {
            Some(d) => (d.year(), d.month(), d.day_of_month(), d.hour(), d.minute(), d.day_of_week()),
            None => (1970, 1, 1, 0, 0, 4),
        }
    }
}

/// 24-hour clock unless you chose 12 hours (or the phone uses 12 hours and you left it on "System").
pub fn use_24h() -> bool {
    match crate::data::prefs::load().clock.as_str() {
        "12" => false,
        "24" => true,
        _ => {
            let Some(src) = gtk::gio::SettingsSchemaSource::default() else { return true };
            if src.lookup("org.gnome.desktop.interface", true).is_none() {
                return true;
            }
            use gtk::prelude::*;
            gtk::gio::Settings::new("org.gnome.desktop.interface").string("clock-format") != "12h"
        }
    }
}

/// "14:05" or "2:05 PM".
pub fn clock(z: &Zone, t: i64) -> String {
    let (_, _, _, h, m, _) = z.parts(t);
    if use_24h() {
        format!("{h:02}:{m:02}")
    } else {
        let (hh, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
        format!("{hh}:{m:02} {ap}")
    }
}

pub fn weekday_short(wd: i32) -> &'static str {
    match wd {
        1 => t("Mon"),
        2 => t("Tue"),
        3 => t("Wed"),
        4 => t("Thu"),
        5 => t("Fri"),
        6 => t("Sat"),
        _ => t("Sun"),
    }
}

pub fn weekday_long(wd: i32) -> &'static str {
    match wd {
        1 => t("Monday"),
        2 => t("Tuesday"),
        3 => t("Wednesday"),
        4 => t("Thursday"),
        5 => t("Friday"),
        6 => t("Saturday"),
        _ => t("Sunday"),
    }
}

/// German writes a dot after the day: 30. Dezember.
fn dot() -> &'static str {
    if crate::i18n::language() == "de" { "." } else { "" }
}

pub fn month_short(m: i32) -> &'static str {
    match m {
        1 => t("Jan"),
        2 => t("Feb"),
        3 => t("Mar"),
        4 => t("Apr"),
        5 => t("May"),
        6 => t("Jun"),
        7 => t("Jul"),
        8 => t("Aug"),
        9 => t("Sep"),
        10 => t("Oct"),
        11 => t("Nov"),
        _ => t("Dec"),
    }
}

/// "Mon 14 Dec, 14:05".
pub fn date_time(z: &Zone, t: i64) -> String {
    let (_, m, d, _, _, wd) = z.parts(t);
    format!("{} {d}{} {}, {}", weekday_short(wd), dot(), month_short(m), clock(z, t))
}

/// "5 min ago", "2 h ago", or the date.
/// [ago] in the middle of a sentence ("updated just now"): a capital first letter made small.
pub fn ago_inline(at: i64) -> String {
    let s = ago(at);
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_uppercase() && c.clone().next().is_some_and(|n| n.is_lowercase() || n == ' ') => f.to_lowercase().chain(c).collect(),
        _ => s,
    }
}

pub fn ago(at: i64) -> String {
    let d = (now() - at).max(0);
    if d < 60 {
        crate::i18n::t("Just now").to_string()
    } else if d < 3600 {
        crate::i18n::f("{n} min ago", &[("n", &(d / 60))])
    } else if d < 86400 {
        crate::i18n::f("{n} h ago", &[("n", &(d / 3600))])
    } else {
        date_time(&Zone::local(), at)
    }
}

// ---------------------------------------------------------------- calendar dates

/// A day in the calendar (no time, no zone): collections happen on dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

impl Date {
    pub fn new(y: i32, m: u32, d: u32) -> Date {
        Date { y, m, d }
    }
    /// "2026-12-14" (or the date part of "2026-12-14T00:00:00.000Z").
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.get(..10)?;
        let (y, rest) = s.split_once('-')?;
        let (m, d) = rest.split_once('-')?;
        let (y, m, d) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
        ((1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)).then_some(Date { y, m, d })
    }
    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    pub fn days(self) -> i64 {
        let y = if self.m <= 2 { self.y as i64 - 1 } else { self.y as i64 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (self.m as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }
    pub fn from_days(z: i64) -> Date {
        let z = z + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
        Date { y, m, d }
    }
    pub fn add(self, n: i64) -> Date {
        Date::from_days(self.days() + n)
    }
    /// 1 = Monday … 7 = Sunday.
    pub fn weekday(self) -> i32 {
        ((self.days() + 3).rem_euclid(7) + 1) as i32
    }
    pub fn first_of_month(self) -> Date {
        Date { d: 1, ..self }
    }
    /// The first day of the month `n` months away.
    pub fn add_months(self, n: i32) -> Date {
        let idx = self.y * 12 + self.m as i32 - 1 + n;
        Date { y: idx.div_euclid(12), m: (idx.rem_euclid(12) + 1) as u32, d: 1 }
    }
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
    /// "20261214" (iCalendar).
    pub fn compact(self) -> String {
        format!("{:04}{:02}{:02}", self.y, self.m, self.d)
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// Today on the phone's clock. For tests: BINCTRL_TODAY=2026-04-05 pretends it's that day.
pub fn today() -> Date {
    if let Some(d) = hook!("BINCTRL_TODAY").ok().and_then(|s| Date::parse(&s)) {
        return d;
    }
    let (y, m, d, _, _, _) = Zone::local().parts(now());
    Date::new(y, m as u32, d as u32)
}

/// Minutes since local midnight now (BINCTRL_NOW=19:05 pretends it's that time, for tests).
pub fn minutes_now() -> i32 {
    if let Some((h, m)) = hook!("BINCTRL_NOW").ok().and_then(|s| parse_hm(&s)) {
        return h * 60 + m;
    }
    let (_, _, _, h, m, _) = Zone::local().parts(now());
    h * 60 + m
}

/// "07:30" → (7, 30).
pub fn parse_hm(s: &str) -> Option<(i32, i32)> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (i32, i32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

/// "07:30" or "7:30 AM" for a stored "07:30".
pub fn hm_label(s: &str) -> String {
    let Some((h, m)) = parse_hm(s) else { return s.to_string() };
    if use_24h() {
        format!("{h:02}:{m:02}")
    } else {
        format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
    }
}

pub fn month_long(m: u32) -> &'static str {
    match m {
        1 => t("January"),
        2 => t("February"),
        3 => t("March"),
        4 => t("April"),
        5 => t("May "),
        6 => t("June"),
        7 => t("July"),
        8 => t("August"),
        9 => t("September"),
        10 => t("October"),
        11 => t("November"),
        _ => t("December"),
    }
}

/// "December 2026".
pub fn month_title(d: Date) -> String {
    crate::i18n::f("{month} {year}", &[("month", &month_long(d.m).trim()), ("year", &d.y)])
}

/// "Mon 14 Dec".
pub fn date_label(d: Date) -> String {
    format!("{} {}{} {}", weekday_short(d.weekday()), d.d, dot(), month_short(d.m as i32))
}

/// "Monday 14 December".
pub fn date_long(d: Date) -> String {
    format!("{} {}{} {}", weekday_long(d.weekday()), d.d, dot(), month_long(d.m).trim())
}

/// "Today", "Tomorrow", "Monday" (within a week) or "Mon 14 Dec".
pub fn relative_day(d: Date, today: Date) -> String {
    match d.days() - today.days() {
        0 => t("Today").into(),
        1 => t("Tomorrow").into(),
        -1 => t("Yesterday").into(),
        2..=6 => weekday_long(d.weekday()).into(),
        _ => date_label(d),
    }
}

/// "in 3 days", "in 2 weeks".
pub fn in_days(n: i64) -> String {
    match n {
        0 => t("today").into(),
        1 => t("tomorrow").into(),
        2..=13 => crate::i18n::f("in {n} days", &[("n", &n)]),
        _ => crate::i18n::f("in {n} weeks", &[("n", &(n / 7))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        let d = Date::parse("2026-12-14T00:00:00.000Z").unwrap();
        assert_eq!(d, Date::new(2026, 12, 14));
        assert_eq!(d.weekday(), 1);
        assert_eq!(Date::from_days(d.days()), d);
        assert_eq!(d.add(18).iso(), "2027-01-01");
        assert_eq!(Date::new(2024, 2, 28).add(1), Date::new(2024, 2, 29));
        assert_eq!(d.add_months(1), Date::new(2027, 1, 1));
        assert_eq!(d.add_months(-12), Date::new(2025, 12, 1));
        assert_eq!(Date::new(1970, 1, 1).days(), 0);
        assert_eq!(Date::new(1970, 1, 1).weekday(), 4);
        assert!(Date::parse("2026-02-30").is_none());
        assert_eq!(parse_hm("19:05"), Some((19, 5)));
        assert_eq!(parse_hm("24:00"), None);
    }
}
