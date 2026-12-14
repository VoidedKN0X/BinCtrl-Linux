// SPDX-License-Identifier: GPL-3.0-only
//! Hostile server data: every Recycle! answer replaced by errors, rate limits, broken bodies and
//! recorded answers with fields made null, of the wrong type, huge or very long. Fetching, parsing,
//! the reminders and the calendar export must fail gracefully, never panic.
//! `cargo test --features testhooks`; `FUZZ_RECORD=src/fuzz-fixtures` records fresh answers.

use crate::fuzzmock::{mutate, plain_cases, Mock, Rng};
use crate::model::AddressData;
use crate::time::Date;
use serde_json::Value;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/fuzz-fixtures");

fn exercise(d: &AddressData) {
    let a = crate::data::addresses::Address { zipcode: "9000".into(), house_number: "1".into(), ..Default::default() };
    let p = crate::data::prefs::Prefs::default();
    let today = Date::new(2026, 12, 14);
    for i in 0..30 {
        let day = today.add(i);
        let _ = d.on(day);
        for k in [crate::remind::Kind::Evening, crate::remind::Kind::Morning] {
            let _ = crate::remind::compose(k, &a, d, day, &p, i % 2 == 0);
        }
    }
    let _ = crate::ics::build(&a, d, today, true, "20261214T000000Z");
}

#[test]
fn hostile_answers_never_panic() {
    let tmp = std::env::temp_dir().join(format!("binctrl-fuzz-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    unsafe {
        std::env::set_var("HOME", &tmp);
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
        std::env::set_var("XDG_CACHE_HOME", tmp.join("cache"));
        std::env::set_var("XDG_DATA_HOME", tmp.join("data"));
    }
    let mock = Mock::start();
    unsafe { std::env::set_var("BINCTRL_TEST_BASE", &mock.base) };
    let rt = crate::rt::rt();
    // A real street for recording: the first Veldstraat in 9000 Gent.
    let street = if std::env::var("FUZZ_RECORD").is_ok() {
        mock.answer(200, "{}", false);
        rt.block_on(crate::api::streets("Veldstraat".into(), "9000-44021".into())).ok().and_then(|v| v.first().map(|s| s.id.clone())).unwrap_or_default()
    } else {
        "street".to_string()
    };
    let (zip, house) = ("9000-44021".to_string(), "1".to_string());
    type Call = Box<dyn Fn() -> Option<AddressData>>;
    let (z, s, h) = (zip.clone(), street.clone(), house.clone());
    let calls: Vec<(&str, Call)> = vec![
        ("_api_fostplus_be_recyclecms_public_v1_zipcodes", Box::new(move || {
            let _ = rt.block_on(crate::api::zipcodes("9000".into()));
            None
        })),
        ("_api_fostplus_be_recyclecms_public_v1_streets", Box::new(move || {
            let _ = rt.block_on(crate::api::streets("Veldstraat".into(), "9000-44021".into()));
            None
        })),
        ("_api_fostplus_be_recyclecms_public_v1_collections", Box::new(move || {
            let (c, f) = rt.block_on(crate::api::collections(z.clone(), s.clone(), h.clone(), Date::new(2026, 12, 1), Date::new(2027, 2, 1))).ok()?;
            Some(AddressData { collections: c, fractions: f, ..Default::default() })
        })),
        ("_api_fostplus_be_recyclecms_public_v1_fractions", Box::new({
            let (z, s, h) = (zip.clone(), street.clone(), house.clone());
            move || {
                let g = rt.block_on(crate::api::guide(z.clone(), s.clone(), h.clone())).ok()?;
                Some(AddressData { guide: g, ..Default::default() })
            }
        })),
        ("_api_fostplus_be_recyclecms_public_v1_collection_points_recycling_parks", Box::new(move || {
            let p = rt.block_on(crate::api::parks("9000-44021".into(), "nl")).ok()?;
            Some(AddressData { parks: p, ..Default::default() })
        })),
        ("_api_fostplus_be_recyclecms_public_v1_organisations_9000_44021", Box::new(move || {
            let o = rt.block_on(crate::api::organisation("9000-44021".into())).ok()?;
            Some(AddressData { organisation: o, ..Default::default() })
        })),
    ];
    if let Ok(dir) = std::env::var("FUZZ_RECORD") {
        let _ = std::fs::create_dir_all(&dir);
        for (_, c) in &calls {
            c();
        }
        return;
    }
    let mut rng = Rng::new(11);
    for (name, call) in &calls {
        for (st, body, trunc) in plain_cases() {
            mock.answer(st, body, trunc);
            if let Some(d) = call() {
                exercise(&d);
            }
        }
        let Ok(text) = std::fs::read_to_string(format!("{FIX}/{name}.json")) else { panic!("no fixture {name}") };
        let base: Value = serde_json::from_str(&text).unwrap();
        mock.answer(200, text.clone(), false);
        if let Some(d) = call() {
            exercise(&d);
        }
        for i in 0..250 {
            let m = mutate(&base, &mut rng, 1 + i % 6);
            mock.answer(200, serde_json::to_vec(&m).unwrap(), false);
            if let Some(d) = call() {
                exercise(&d);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
