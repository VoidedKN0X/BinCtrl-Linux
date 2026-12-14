// SPDX-License-Identifier: GPL-3.0-only
//! Backup and restore: your addresses and the plain settings, as JSON. Never the app lock's PIN or
//! keys.

use serde::{Deserialize, Serialize};

use crate::data::addresses::{Address, Addresses};
use crate::data::prefs::Prefs;

const APP: &str = "BinCtrl";
const FORMAT: i64 = 1;
pub const MAX_BYTES: usize = 512 * 1024;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportedSettings {
    pub theme: Option<String>,
    pub wallpaper_colour: Option<bool>,
    pub reduce_transparency: Option<bool>,
    pub remind_evening: Option<bool>,
    pub evening_time: Option<String>,
    pub remind_morning: Option<bool>,
    pub morning_time: Option<String>,
    pub muted_fractions: Option<Vec<String>>,
    pub remind_events: Option<bool>,
    pub show_events: Option<bool>,
    pub upcoming_weeks: Option<u32>,
    pub clock: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsExport {
    pub app: String,
    pub format: i64,
    pub created: Option<String>,
    pub app_version: Option<String>,
    pub addresses: Vec<Address>,
    pub settings: ExportedSettings,
}

impl Default for SettingsExport {
    fn default() -> Self {
        Self { app: APP.into(), format: FORMAT, created: None, app_version: None, addresses: vec![], settings: ExportedSettings::default() }
    }
}

pub fn export(addresses: &Addresses, p: &Prefs, created: String) -> String {
    let e = SettingsExport {
        created: Some(created),
        app_version: Some(env!("CARGO_PKG_VERSION").into()),
        addresses: addresses.list.clone(),
        settings: ExportedSettings {
            theme: Some(p.theme.clone()),
            wallpaper_colour: Some(p.wallpaper_colour),
            reduce_transparency: Some(p.reduce_transparency),
            remind_evening: Some(p.remind_evening),
            evening_time: Some(p.evening_time.clone()),
            remind_morning: Some(p.remind_morning),
            morning_time: Some(p.morning_time.clone()),
            muted_fractions: Some(p.muted_fractions.clone()),
            remind_events: Some(p.remind_events),
            show_events: Some(p.show_events),
            upcoming_weeks: Some(p.upcoming_weeks),
            clock: Some(p.clock.clone()),
        },
        ..Default::default()
    };
    serde_json::to_string_pretty(&e).unwrap_or_default()
}

#[derive(Debug, PartialEq)]
pub enum ImportError {
    NotValid,
    TooNew,
}

fn short(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(|c| c.is_control())
}

fn plausible(a: &Address) -> bool {
    !a.id.is_empty()
        && a.id.len() <= 40
        && a.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !a.zipcode_id.trim().is_empty()
        && short(&a.zipcode_id, 40)
        && !a.street_id.trim().is_empty()
        && short(&a.street_id, 200)
        && !a.house_number.trim().is_empty()
        && short(&a.house_number, 20)
        && short(&a.zipcode, 10)
        && a.nickname.as_deref().is_none_or(|n| short(n, 60))
        && a.street.0.values().chain(a.city.0.values()).all(|v| short(v, 200))
}

/// Reads and checks an export. Nothing changes here.
pub fn parse(text: &str) -> Result<SettingsExport, ImportError> {
    let e: SettingsExport = serde_json::from_str(text).map_err(|_| ImportError::NotValid)?;
    if e.app != APP {
        return Err(ImportError::NotValid);
    }
    if e.format > FORMAT {
        return Err(ImportError::TooNew);
    }
    if e.addresses.len() > crate::data::addresses::MAX_ADDRESSES || !e.addresses.iter().all(plausible) {
        return Err(ImportError::NotValid);
    }
    Ok(e)
}

/// Your addresses become the export's.
pub fn apply_addresses(d: &mut Addresses, e: &SettingsExport) {
    let mut list: Vec<Address> = vec![];
    for a in &e.addresses {
        if !list.iter().any(|x: &Address| x.id == a.id || x.same_place(a)) {
            list.push(a.clone());
        }
    }
    d.list = list;
}

fn one_of(v: &Option<String>, allowed: &[&str]) -> Option<String> {
    v.as_ref().filter(|x| allowed.contains(&x.as_str())).cloned()
}

/// The settings with the export's; anything missing or unknown keeps its value.
pub fn apply_settings(p: &mut Prefs, s: &ExportedSettings) {
    if let Some(v) = one_of(&s.theme, &["system", "light", "dark", "black"]) {
        p.theme = v;
    }
    if let Some(v) = one_of(&s.clock, &["system", "24", "12"]) {
        p.clock = v;
    }
    if let Some(v) = s.evening_time.as_ref().filter(|t| crate::time::parse_hm(t).is_some()) {
        p.evening_time = v.clone();
    }
    if let Some(v) = s.morning_time.as_ref().filter(|t| crate::time::parse_hm(t).is_some()) {
        p.morning_time = v.clone();
    }
    if let Some(v) = s.upcoming_weeks.filter(|w| (2..=52).contains(w)) {
        p.upcoming_weeks = v;
    }
    if let Some(v) = &s.muted_fractions {
        p.muted_fractions = v.iter().filter(|x| short(x, 64)).take(64).cloned().collect();
    }
    for (src, dst) in [
        (s.wallpaper_colour, &mut p.wallpaper_colour),
        (s.reduce_transparency, &mut p.reduce_transparency),
        (s.remind_evening, &mut p.remind_evening),
        (s.remind_morning, &mut p.remind_morning),
        (s.remind_events, &mut p.remind_events),
        (s.show_events, &mut p.show_events),
    ] {
        if let Some(v) = src {
            *dst = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut d = Addresses::default();
        d.list.push(Address { id: "abc".into(), zipcode_id: "9000-44021".into(), zipcode: "9000".into(), street_id: "https://data.vlaanderen.be/id/straatnaam-1".into(), house_number: "1".into(), remind: true, ..Default::default() });
        let mut p = Prefs::default();
        p.remind_evening = true;
        p.evening_time = "20:30".into();
        let text = export(&d, &p, "2026-12-14T12:00:00+01:00".into());
        let e = parse(&text).unwrap();
        assert_eq!(e.addresses.len(), 1);
        let mut q = Prefs::default();
        apply_settings(&mut q, &e.settings);
        assert!(q.remind_evening);
        assert_eq!(q.evening_time, "20:30");
        assert_eq!(parse("{\"app\":\"BinCtrl\",\"format\":2}").err(), Some(ImportError::TooNew));
        assert_eq!(parse("{\"app\":\"Other\"}").err(), Some(ImportError::NotValid));
        let bad = text.replace("\"1\"", "\"\"");
        assert_eq!(parse(&bad).err(), Some(ImportError::NotValid));
    }
}
