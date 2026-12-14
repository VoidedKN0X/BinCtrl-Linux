// SPDX-License-Identifier: GPL-3.0-only
//! The collection calendar as an iCalendar (.ics) file: one all-day event per fraction and day, from
//! today on, for a calendar app (DateCtrl imports it into the calendar you pick, skipping events it
//! already has: the UIDs stay the same from one export to the next).

use crate::data::addresses::Address;
use crate::i18n::{f, t};
use crate::model::AddressData;
use crate::time::Date;

/// Escapes a TEXT value (RFC 5545 3.3.11).
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\r', "").replace('\n', "\\n")
}

/// Folds a content line at 75 octets (RFC 5545 3.1), on character boundaries.
fn fold(line: &str) -> String {
    let mut out = String::new();
    let mut len = 0;
    for c in line.chars() {
        let n = c.len_utf8();
        if len + n > 75 {
            out.push_str("\r\n ");
            len = 1;
        }
        out.push(c);
        len += n;
    }
    out.push_str("\r\n");
    out
}

/// The .ics text for `a` from `from` on (cancelled collections left out, moved ones on their new day).
pub fn build(a: &Address, d: &AddressData, from: Date, with_events: bool, stamp: &str) -> String {
    let mut s = String::new();
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//VKNXWorks//BinCtrl//EN", "CALSCALE:GREGORIAN", "METHOD:PUBLISH"] {
        s.push_str(&fold(l));
    }
    s.push_str(&fold(&format!("X-WR-CALNAME:{}", esc(&f("Waste collection · {address}", &[("address", &a.title())])))));
    for c in &d.collections {
        let Some(day) = c.day() else { continue };
        if day < from || c.is_cancelled() {
            continue;
        }
        let (summary, desc) = if let Some(e) = &c.event {
            if !with_events {
                continue;
            }
            (e.title.get(), [e.introduction.get(), e.description.get(), e.link.get()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n"))
        } else {
            let Some(fr) = d.fraction(&c.fraction) else { continue };
            let mut desc = format!("{}, {}", a.street_line(), a.city_line());
            if let Some(m) = c.moved_from.as_deref().and_then(Date::parse) {
                desc.push_str("\n");
                desc.push_str(&f("Instead of {day}", &[("day", &crate::time::date_label(m))]));
                let why = c.reason.get();
                if !why.is_empty() {
                    desc.push_str(&format!(" ({why})"));
                }
            }
            (fr.name.get(), desc)
        };
        let uid: String = format!("{}-{}@binctrl", c.id, a.id).chars().filter(|ch| ch.is_ascii_alphanumeric() || "-@.".contains(*ch)).collect();
        s.push_str(&fold("BEGIN:VEVENT"));
        s.push_str(&fold(&format!("UID:{uid}")));
        s.push_str(&fold(&format!("DTSTAMP:{stamp}")));
        s.push_str(&fold(&format!("DTSTART;VALUE=DATE:{}", day.compact())));
        s.push_str(&fold(&format!("DTEND;VALUE=DATE:{}", day.add(1).compact())));
        s.push_str(&fold(&format!("SUMMARY:{}", esc(&summary))));
        if !desc.is_empty() {
            s.push_str(&fold(&format!("DESCRIPTION:{}", esc(&desc))));
        }
        s.push_str(&fold(&format!("CATEGORIES:{}", esc(t("Waste collection")))));
        s.push_str(&fold("TRANSP:TRANSPARENT"));
        s.push_str(&fold("END:VEVENT"));
    }
    s.push_str(&fold("END:VCALENDAR"));
    s
}

/// "20261214T193000Z" for now.
pub fn stamp_now() -> String {
    let n = crate::time::now();
    let d = Date::from_days(n.div_euclid(86400));
    let r = n.rem_euclid(86400);
    format!("{}T{:02}{:02}{:02}Z", d.compact(), r / 3600, (r / 60) % 60, r % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Collection, Fraction, Names};

    #[test]
    fn ics() {
        let a = Address { id: "x".into(), zipcode: "9000".into(), street: Names([("nl".to_string(), "Veldstraat".to_string())].into()), house_number: "1".into(), ..Default::default() };
        let mut d = AddressData::default();
        d.fractions.insert("f".into(), Fraction { id: "f".into(), name: Names([("nl".to_string(), "PMD, blauw".to_string())].into()), ..Default::default() });
        d.collections.push(Collection { id: "c1".into(), date: "2026-12-21".into(), fraction: "f".into(), ..Default::default() });
        d.collections.push(Collection { id: "c2".into(), date: "2026-12-28".into(), fraction: "f".into(), moved_to: Some("2026-12-29".into()), ..Default::default() });
        d.collections.push(Collection { id: "c0".into(), date: "2026-12-01".into(), fraction: "f".into(), ..Default::default() });
        let s = build(&a, &d, Date::new(2026, 12, 14), true, "20261214T120000Z");
        assert!(s.contains("DTSTART;VALUE=DATE:20261221\r\n"));
        assert!(s.contains("DTEND;VALUE=DATE:20261222\r\n"));
        assert!(s.contains("SUMMARY:PMD\\, blauw\r\n"));
        assert_eq!(s.matches("BEGIN:VEVENT").count(), 1);
        assert!(s.lines().all(|l| l.len() <= 76));
        assert!(stamp_now().ends_with('Z'));
    }
}
