// SPDX-License-Identifier: GPL-3.0-only
//! What BinCtrl keeps from the Recycle! API, in its own small shapes (the API's answers are big and
//! repeat every fraction in full with every collection): the collections of an address, its
//! fractions with their colours and logos, the sorting guide, recycling parks, other collection
//! points and the waste company. Texts come in Dutch, French, German and English; [Names::get] picks
//! the app's language.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::time::Date;

/// One text in the API's languages ("nl", "fr", "de", "en").
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct Names(pub BTreeMap<String, String>);

impl Names {
    pub fn from_json(v: Option<&serde_json::Value>) -> Names {
        let mut m = BTreeMap::new();
        if let Some(o) = v.and_then(|v| v.as_object()) {
            for (k, x) in o {
                if let Some(s) = x.as_str() {
                    m.insert(k.clone(), s.to_string());
                }
            }
        } else if let Some(s) = v.and_then(|v| v.as_str()) {
            m.insert("nl".into(), s.to_string());
        }
        Names(m)
    }
    /// In the app's language, else the first of Dutch, French, English, German that has it. "-" and
    /// blanks count as missing (the API uses them for "nothing here").
    pub fn get(&self) -> String {
        self.get_in(crate::i18n::language())
    }
    pub fn get_in(&self, lang: &str) -> String {
        let ok = |s: &&String| !s.trim().is_empty() && s.trim() != "-" && s.trim() != "/";
        for l in [lang, "nl", "fr", "en", "de"] {
            if let Some(s) = self.0.get(l).filter(ok) {
                return s.trim().to_string();
            }
        }
        self.0.values().find(ok).map(|s| s.trim().to_string()).unwrap_or_default()
    }
    pub fn is_empty(&self) -> bool {
        self.get().is_empty()
    }
}

/// A kind of waste as the waste company collects it (PMD, paper-cardboard, residual waste, …).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Fraction {
    pub id: String,
    pub name: Names,
    /// The fraction's own colour (`colors.base`, else `color`).
    pub color: String,
    /// A deeper tone of it, and the text colour on it.
    pub accent: String,
    pub text_color: String,
    /// The logo (asset path, "public/…png"), the regular one and the one for dark fills.
    pub logo: String,
    pub logo_reversed: String,
    /// What the logo stands for ("Large household waste (request)"): often says more than the translated name.
    pub logo_name: Names,
}

impl Fraction {
    pub fn from_json(v: &serde_json::Value) -> Option<Fraction> {
        let id = v.get("id").and_then(|x| x.as_str())?.to_string();
        let s = |p: &[&str]| -> String {
            let mut cur = v;
            for k in p {
                match cur.get(k) {
                    Some(x) => cur = x,
                    None => return String::new(),
                }
            }
            cur.as_str().unwrap_or_default().to_string()
        };
        let color = Some(s(&["colors", "base"])).filter(|c| !c.is_empty()).unwrap_or_else(|| s(&["color"]));
        let logo = |kind: &str| -> String {
            for size in ["3x", "2x", "1x"] {
                let l = s(&["logo", kind, size]);
                if !l.is_empty() {
                    return l;
                }
            }
            String::new()
        };
        Some(Fraction {
            id,
            name: Names::from_json(v.get("name")),
            color: valid_hex(&color).unwrap_or_else(|| "#8A8F98".into()),
            accent: valid_hex(&s(&["colors", "accent"])).unwrap_or_default(),
            text_color: valid_hex(&s(&["colors", "text"])).unwrap_or_default(),
            logo: logo("regular"),
            logo_reversed: logo("reversed"),
            logo_name: Names::from_json(v.get("logo").and_then(|l| l.get("name"))),
        })
    }
}

/// "#66C3FA" when it is one (it goes into CSS and Pango markup, so nothing else gets through).
pub fn valid_hex(s: &str) -> Option<String> {
    let s = s.trim();
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| s.to_uppercase())
}

/// An event the waste company announces (a collection day for something special, a campaign).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Event {
    pub title: Names,
    pub introduction: Names,
    pub description: Names,
    pub link: Names,
}

/// One collection (or event) on one day.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Collection {
    pub id: String,
    /// "2026-12-14".
    pub date: String,
    /// The fraction's id (empty for an event).
    pub fraction: String,
    /// Not on this day any more: moved to this date (or "" when it was just cancelled).
    pub moved_to: Option<String>,
    /// Comes instead of the collection on this date.
    pub moved_from: Option<String>,
    /// Why it changed ("Public holiday").
    pub reason: Names,
    pub event: Option<Event>,
}

impl Collection {
    pub fn day(&self) -> Option<Date> {
        Date::parse(&self.date)
    }
    /// Cancelled or moved away: nothing is collected on this day.
    pub fn is_cancelled(&self) -> bool {
        self.moved_to.is_some()
    }
    /// Changed in any way (moved here, moved away, cancelled).
    pub fn is_changed(&self) -> bool {
        self.moved_to.is_some() || self.moved_from.is_some()
    }
    pub fn is_event(&self) -> bool {
        self.event.is_some()
    }
}

/// A node of the sorting guide: a fraction has a tree of these, the leaves say what goes in and what
/// doesn't.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GuideNode {
    pub title: Names,
    pub subtitle: Names,
    /// A picture (asset path), per language.
    pub image: Names,
    pub includes: Names,
    pub excludes: Names,
    pub information: Names,
    /// More about it on the waste company's site.
    pub link: Names,
    pub children: Vec<GuideNode>,
}

impl GuideNode {
    pub fn from_json(v: &serde_json::Value) -> GuideNode {
        let rules = v.get("rules");
        let image = v.get("image").and_then(|i| i.get("2x").or(i.get("3x")).or(i.get("1x")));
        let link = v.get("link").and_then(|l| l.get("external"));
        GuideNode {
            title: Names::from_json(v.get("title")),
            subtitle: Names::from_json(v.get("subtitle")),
            image: Names::from_json(image),
            includes: Names::from_json(rules.and_then(|r| r.get("includes"))),
            excludes: Names::from_json(rules.and_then(|r| r.get("excludes"))),
            information: Names::from_json(rules.and_then(|r| r.get("information"))),
            link: Names::from_json(link),
            children: v.get("variations").and_then(|x| x.as_array()).map(|a| a.iter().map(GuideNode::from_json).collect()).unwrap_or_default(),
        }
    }
    pub fn has_rules(&self) -> bool {
        !self.includes.is_empty() || !self.excludes.is_empty() || !self.information.is_empty()
    }
}

/// A fraction in the sorting guide.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GuideFraction {
    pub fraction: Fraction,
    pub nodes: Vec<GuideNode>,
}

/// Opening hours of one weekday (0 = Sunday … 6 = Saturday, as the API counts).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OpeningDay {
    pub day: u8,
    /// ("09:30", "17:10").
    pub hours: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OpeningPeriod {
    pub name: String,
    pub from: String,
    pub until: String,
    pub days: Vec<OpeningDay>,
}

/// A day with other hours (a holiday): closed, or these hours.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ExceptionDay {
    pub date: String,
    pub open: bool,
    pub hours: Vec<(String, String)>,
}

/// A recycling park or another collection point (glass bin, Bebat point, thrift store).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Point {
    pub id: String,
    /// "recycling-park", "glassbin", "battery-collection-point", "thrift-store".
    pub kind: String,
    pub kind_name: Names,
    pub name: Names,
    pub street: String,
    pub house_number: String,
    pub zipcode: String,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub periods: Vec<OpeningPeriod>,
    pub exceptions: Vec<ExceptionDay>,
    /// What to know before you go (access rules, specific info).
    pub info: Names,
    pub access: Names,
    pub more_link: Names,
    pub more_title: Names,
}

fn hours_of(v: Option<&serde_json::Value>) -> Vec<(String, String)> {
    v.and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|h| Some((h.get("from")?.as_str()?.to_string(), h.get("until")?.as_str()?.to_string()))).collect())
        .unwrap_or_default()
}

fn title_case(s: &str) -> String {
    // The API writes many streets in capitals ("STAPSTEENWEG").
    if s.chars().any(|c| c.is_lowercase()) {
        return s.to_string();
    }
    let mut out = String::new();
    let mut start = true;
    for c in s.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        start = !c.is_alphanumeric() && c != '\'';
    }
    out
}

impl Point {
    pub fn from_json(v: &serde_json::Value) -> Option<Point> {
        let id = v.get("id")?.as_str()?.to_string();
        let st = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().trim().to_string();
        let (lat, lon) = match (v.get("latitude").and_then(|x| x.as_f64()), v.get("longitude").and_then(|x| x.as_f64())) {
            (Some(a), Some(b)) => (a, b),
            _ => {
                let c = v.get("location").and_then(|l| l.get("coordinates")).and_then(|c| c.as_array());
                (c.and_then(|c| c.get(1)).and_then(|x| x.as_f64()).unwrap_or(0.0), c.and_then(|c| c.first()).and_then(|x| x.as_f64()).unwrap_or(0.0))
            }
        };
        let periods = v
            .get("openingPeriods")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .map(|p| OpeningPeriod {
                        name: p.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                        from: p.get("from").and_then(|x| x.as_str()).unwrap_or_default().chars().take(10).collect(),
                        until: p.get("until").and_then(|x| x.as_str()).unwrap_or_default().chars().take(10).collect(),
                        days: p
                            .get("openingDays")
                            .and_then(|x| x.as_array())
                            .map(|d| d.iter().filter_map(|d| Some(OpeningDay { day: d.get("day")?.as_u64()? as u8 % 7, hours: hours_of(d.get("openingHours")) })).collect())
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let exceptions = v
            .get("exceptionDays")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        Some(ExceptionDay {
                            date: e.get("date")?.as_str()?.chars().take(10).collect(),
                            open: e.get("open").and_then(|x| x.as_bool()).unwrap_or(false),
                            hours: hours_of(e.get("openingHours")),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let info = v.get("info");
        let rules = info.and_then(|i| i.get("rules"));
        let more = info.and_then(|i| i.get("moreInfo"));
        let name = {
            let d = Names::from_json(v.get("displayName"));
            if d.is_empty() { Names::from_json(v.get("name")) } else { d }
        };
        Some(Point {
            id,
            kind: v.get("type").and_then(|t| t.get("key")).and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            kind_name: Names::from_json(v.get("type").and_then(|t| t.get("name"))),
            name: Names(name.0.into_iter().map(|(k, s)| (k, title_case(&s))).collect()),
            street: title_case(&st("street")),
            house_number: [st("houseNumber"), st("busNumber")].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" "),
            zipcode: st("zipcode"),
            city: title_case(&st("city")),
            lat,
            lon,
            periods,
            exceptions,
            info: Names::from_json(rules.and_then(|r| r.get("specific"))),
            access: Names::from_json(rules.and_then(|r| r.get("access")).and_then(|a| a.get("description"))),
            more_link: Names::from_json(more.and_then(|m| m.get("link"))),
            more_title: Names::from_json(more.and_then(|m| m.get("linkTitle"))),
        })
    }

    /// "Proeftuinstraat 43, 9000 Gent".
    pub fn address(&self) -> String {
        let street = [self.street.as_str(), self.house_number.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let place = [self.zipcode.as_str(), self.city.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        [street, place].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// The opening period that holds `day`.
    pub fn period(&self, day: Date) -> Option<&OpeningPeriod> {
        let iso = day.iso();
        self.periods.iter().find(|p| (p.from.is_empty() || p.from.as_str() <= iso.as_str()) && (p.until.is_empty() || p.until.as_str() >= iso.as_str()))
    }

    /// The hours on `day`: an exception day first, else the weekday's hours (empty: closed).
    pub fn hours_on(&self, day: Date) -> Vec<(String, String)> {
        let iso = day.iso();
        if let Some(e) = self.exceptions.iter().find(|e| e.date == iso) {
            return if e.open { e.hours.clone() } else { vec![] };
        }
        let wd = (day.weekday() % 7) as u8;
        self.period(day).and_then(|p| p.days.iter().find(|d| d.day == wd)).map(|d| d.hours.clone()).unwrap_or_default()
    }

    pub fn has_hours(&self) -> bool {
        self.periods.iter().any(|p| !p.days.is_empty())
    }
}

/// The waste company (intercommunale) of an address.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Organisation {
    pub name: String,
    pub description: Names,
    pub url: Names,
    pub phone: String,
    pub phone_info: Names,
    /// Where to report waste that wasn't collected.
    pub not_collected_url: Names,
}

impl Organisation {
    pub fn from_json(v: &serde_json::Value) -> Option<Organisation> {
        let c = v.get("contact").and_then(|c| c.get("wasteNotCollected"));
        Some(Organisation {
            name: v.get("name")?.as_str()?.to_string(),
            description: Names::from_json(v.get("description")),
            url: Names::from_json(v.get("url")),
            phone: c.and_then(|c| c.get("phone")).and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            phone_info: Names::from_json(c.and_then(|c| c.get("info"))),
            not_collected_url: Names::from_json(c.and_then(|c| c.get("url"))),
        })
    }
}

/// Everything known about one address, kept on disk so it all shows offline.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AddressData {
    /// When the collections were fetched (unix seconds), and the dates they cover.
    pub fetched: i64,
    pub from: String,
    pub until: String,
    pub collections: Vec<Collection>,
    /// Every fraction met in the collections or the guide, by id.
    pub fractions: BTreeMap<String, Fraction>,
    pub guide: Vec<GuideFraction>,
    pub guide_fetched: i64,
    pub parks: Vec<Point>,
    pub parks_fetched: i64,
    pub organisation: Option<Organisation>,
}

impl AddressData {
    /// Collections and events on `day` (cancelled ones too, they show struck through).
    pub fn on(&self, day: Date) -> Vec<&Collection> {
        let iso = day.iso();
        self.collections.iter().filter(|c| c.date == iso).collect()
    }
    pub fn fraction(&self, id: &str) -> Option<&Fraction> {
        self.fractions.get(id)
    }
    /// The fraction with its logo's name from the guide: the collections' answer leaves that out.
    pub fn fraction_named(&self, id: &str) -> Option<Fraction> {
        let mut f = self.fraction(id)?.clone();
        if f.logo_name.is_empty() {
            if let Some(g) = self.guide.iter().find(|g| g.fraction.id == id) {
                f.logo_name = g.fraction.logo_name.clone();
            }
        }
        Some(f)
    }
    /// The days from `from` on that have something, in order.
    pub fn days_from(&self, from: Date) -> Vec<Date> {
        let mut d: Vec<Date> = self.collections.iter().filter_map(|c| c.day()).filter(|d| *d >= from).collect();
        d.sort();
        d.dedup();
        d
    }
    pub fn covers(&self, day: Date) -> bool {
        match (Date::parse(&self.from), Date::parse(&self.until)) {
            (Some(a), Some(b)) => day >= a && day <= b,
            _ => false,
        }
    }
}

/// Reads the collections out of the API's `items` (see api::collections).
pub fn collections_from(items: &[serde_json::Value], fractions: &mut BTreeMap<String, Fraction>) -> Vec<Collection> {
    let mut out = vec![];
    for v in items {
        let Some(id) = v.get("id").and_then(|x| x.as_str()) else { continue };
        let Some(ts) = v.get("timestamp").and_then(|x| x.as_str()) else { continue };
        if Date::parse(ts).is_none() {
            continue;
        }
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("collection");
        let mut c = Collection { id: id.to_string(), date: ts.chars().take(10).collect(), ..Default::default() };
        if kind == "event" {
            let e = v.get("event");
            c.event = Some(Event {
                title: Names::from_json(e.and_then(|e| e.get("title"))),
                introduction: Names::from_json(e.and_then(|e| e.get("introduction"))),
                description: Names::from_json(e.and_then(|e| e.get("description"))),
                link: Names::from_json(e.and_then(|e| e.get("externalLink"))),
            });
        } else {
            match v.get("fraction") {
                Some(f) if f.is_object() => {
                    if let Some(fr) = Fraction::from_json(f) {
                        c.fraction = fr.id.clone();
                        fractions.entry(fr.id.clone()).or_insert(fr);
                    }
                }
                Some(f) => c.fraction = f.as_str().unwrap_or_default().to_string(),
                None => {}
            }
            if c.fraction.is_empty() {
                continue;
            }
        }
        if let Some(ex) = v.get("exception").filter(|e| e.is_object()) {
            let date_of = |x: &serde_json::Value| x.get("timestamp").and_then(|t| t.as_str()).map(|t| t.chars().take(10).collect::<String>());
            if let Some(by) = ex.get("replacedBy") {
                c.moved_to = Some(date_of(by).unwrap_or_default());
                // The reason is told on the replacement.
                c.reason = Names::from_json(by.get("exception").and_then(|e| e.get("reason")).and_then(|r| r.get("name")));
            }
            if let Some(from) = ex.get("replaces") {
                c.moved_from = Some(date_of(from).unwrap_or_default());
            }
            let own = Names::from_json(ex.get("reason").and_then(|r| r.get("name")));
            if !own.is_empty() {
                c.reason = own;
            }
            if c.moved_to.is_none() && c.moved_from.is_none() && ex.get("isCancelled").or(ex.get("cancelled")).and_then(|x| x.as_bool()) == Some(true) {
                c.moved_to = Some(String::new());
            }
        }
        out.push(c);
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.is_event().cmp(&b.is_event())));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_collection() {
        let items: Vec<serde_json::Value> = serde_json::from_str(
            r##"[
            {"exception":{"replacedBy":{"exception":{"reason":{"name":{"nl":"Feestdag","en":"Public holiday"}},"replaces":"a"},"timestamp":"2026-04-08T00:00:00.000Z","fraction":"f1","id":"b"}},
             "type":"collection","timestamp":"2026-04-06T00:00:00.000Z",
             "fraction":{"id":"f1","name":{"nl":"PMD","fr":"PMC"},"colors":{"base":"#66C3FA","accent":"#5CB0E1","text":"#01506F"},"logo":{"regular":{"2x":"public/pmd@2x.png"}}},"id":"a"},
            {"exception":{"reason":{"name":{"nl":"Feestdag","en":"Public holiday"}},"replaces":{"timestamp":"2026-04-06T00:00:00.000Z","id":"a"}},
             "type":"collection","timestamp":"2026-04-08T00:00:00.000Z","fraction":{"id":"f1","name":{"nl":"PMD"}},"id":"b"},
            {"type":"event","timestamp":"2026-04-10T00:00:00.000Z","id":"e","event":{"title":{"nl":"Kerstbomen"}}}
        ]"##,
        )
        .unwrap();
        let mut fr = BTreeMap::new();
        let c = collections_from(&items, &mut fr);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].moved_to.as_deref(), Some("2026-04-08"));
        assert!(c[0].is_cancelled());
        assert_eq!(c[0].reason.get_in("en"), "Public holiday");
        assert_eq!(c[1].moved_from.as_deref(), Some("2026-04-06"));
        assert!(!c[1].is_cancelled());
        assert!(c[2].is_event());
        assert_eq!(fr["f1"].color, "#66C3FA");
        assert_eq!(fr["f1"].name.get_in("fr"), "PMC");
        assert_eq!(fr["f1"].logo, "public/pmd@2x.png");
    }

    #[test]
    fn park_hours() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"id":"p","type":{"key":"recycling-park"},"name":{"nl":"GENT"},"street":"STAPSTEENWEG","city":"DESTELBERGEN","zipcode":"9070","latitude":51.0,"longitude":3.8,
            "openingPeriods":[{"name":"2026","from":"2020-01-01T00:00:00.000Z","until":"2099-12-31T00:00:00.000Z","openingDays":[{"day":2,"openingHours":[{"from":"09:30","until":"17:10"}]}]}],
            "exceptionDays":[{"date":"2026-12-22T00:00:00.000Z","open":false,"openingHours":[]}]}"#,
        )
        .unwrap();
        let p = Point::from_json(&v).unwrap();
        assert_eq!(p.street, "Stapsteenweg");
        assert_eq!(p.name.get(), "Gent");
        // 15 December 2026 is a Tuesday (day 2).
        assert_eq!(p.hours_on(Date::new(2026, 12, 15)), vec![("09:30".to_string(), "17:10".to_string())]);
        assert!(p.hours_on(Date::new(2026, 12, 22)).is_empty());
        assert!(p.hours_on(Date::new(2026, 12, 16)).is_empty());
    }
}
