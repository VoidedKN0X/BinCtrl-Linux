// SPDX-License-Identifier: GPL-3.0-only
//! The Recycle! API of Fost Plus, as the recycleapp.be web app uses it: public, read only, no account
//! and no key (only the `x-consumer` header the web app sends). Postcodes, streets, the collections
//! of an address, its fractions and sorting guide, recycling parks and other collection points, and
//! the waste company. Logos and pictures come from assets.recycleapp.be.
//!
//! One HTTPS-only client, answers capped in size.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::i18n::t;
use crate::model::{self, Collection, Fraction, GuideFraction, GuideNode, Organisation, Point};
use crate::time::Date;

const HOST: &str = "api.fostplus.be";
const BASE: &str = "/recyclecms/public/v1";
const ASSETS: &str = "assets.recycleapp.be";
const CONSUMER: &str = "recycleapp.be";

pub const USER_AGENT: &str = concat!("BinCtrl/", env!("CARGO_PKG_VERSION"), " (Linux phone waste calendar)");
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_IMAGE: usize = 2 * 1024 * 1024;

/// The types of other collection points (the API knows them by these ids).
pub const POINT_TYPES: [(&str, &str); 3] = [("glassbin", "5d610b87162c063cc0400102"), ("battery-collection-point", "5d610b87162c063cc0400103"), ("thrift-store", "5d610b87162c063cc0400104")];

#[derive(Debug, Clone)]
pub struct ApiError {
    #[allow(dead_code)]
    pub code: u16,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ApiError {}

pub fn fail<T>(code: u16, message: impl Into<String>) -> anyhow::Result<T> {
    Err(ApiError { code, message: message.into() }.into())
}

/// The failure in plain words.
pub fn humanize(err: &anyhow::Error) -> String {
    if let Some(a) = err.downcast_ref::<ApiError>() {
        return a.message.clone();
    }
    for c in err.chain() {
        if let Some(r) = c.downcast_ref::<reqwest::Error>() {
            if r.is_timeout() {
                return t("Recycle! took too long to answer").into();
            }
            if r.is_connect() {
                return t("Can't reach Recycle!. Check your connection.").into();
            }
            return t("Network error").into();
        }
        if c.downcast_ref::<serde_json::Error>().is_some() {
            return t("Recycle! sent something unexpected").into();
        }
    }
    t("Something went wrong").into()
}

/// For tests: BINCTRL_TEST_BASE=http://127.0.0.1:PORT sends every request to a local test server
/// (the path keeps the real host's name as its first part). Never set in normal use.
pub fn test_base() -> Option<&'static str> {
    static B: OnceLock<Option<String>> = OnceLock::new();
    B.get_or_init(|| hook!("BINCTRL_TEST_BASE").ok().filter(|s| s.starts_with("http://127.0.0.1") || s.starts_with("http://localhost"))).as_deref()
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        let mut b = reqwest::Client::builder().referer(false).user_agent(USER_AGENT).connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(40)).redirect(reqwest::redirect::Policy::limited(3)).gzip(true);
        if test_base().is_none() {
            b = b.https_only(true);
        }
        b.build().expect("http client")
    })
}

fn url(host: &str, path_and_query: &str) -> String {
    match test_base() {
        Some(b) => format!("{b}/{host}{path_and_query}"),
        None => format!("https://{host}{path_and_query}"),
    }
}

/// Percent-encodes a query value.
pub fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

async fn body_of(mut r: reqwest::Response, max: usize) -> anyhow::Result<(u16, Vec<u8>)> {
    let status = r.status().as_u16();
    if r.content_length().is_some_and(|l| l as usize > max) {
        return fail(0, t("Recycle! sent too much data"));
    }
    let mut body = Vec::new();
    while let Some(chunk) = r.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > max {
            return fail(0, t("Recycle! sent too much data"));
        }
    }
    Ok((status, body))
}

async fn call(post: bool, path_and_query: &str) -> anyhow::Result<serde_json::Value> {
    let u = url(HOST, &format!("{BASE}{path_and_query}"));
    let req = if post { client().post(&u).header("Content-Length", "0") } else { client().get(&u) };
    let r = req.header("Accept", "application/json").header("x-consumer", CONSUMER).send().await?;
    let (status, body) = body_of(r, MAX_BYTES).await?;
    if !(200..300).contains(&status) {
        return fail(status, match status {
            404 => t("Recycle! doesn't know this address").to_string(),
            429 => t("Recycle! is busy. Try again in a minute.").to_string(),
            _ => t("Recycle! has a problem right now. Try again later.").to_string(),
        });
    }
    Ok(serde_json::from_slice(&body)?)
}

fn items(v: &serde_json::Value) -> Vec<serde_json::Value> {
    v.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default()
}

/// A postcode with one of its places ("8800 Rumbeke"): the API keeps one id per postcode, so every
/// place of a postcode shares it; the place you pick is what the address shows.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Zipcode {
    /// The API's id ("8800-36015").
    pub id: String,
    pub code: String,
    /// The place ("Rumbeke").
    pub city: model::Names,
    /// The municipality it belongs to ("Roeselare").
    pub municipality: model::Names,
}

impl Zipcode {
    /// The municipality, when it isn't the place itself ("Roeselare" under "8800 Rumbeke").
    pub fn municipality_line(&self) -> String {
        let (c, m) = (self.city.get(), self.municipality.get());
        if m.is_empty() || crate::places::fold(&c) == crate::places::fold(&m) { String::new() } else { m }
    }
}

/// A street in a postcode.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Street {
    pub id: String,
    pub name: model::Names,
}

/// One row per place of every postcode in a /zipcodes answer (8800: Roeselare, then Beveren,
/// Oekene, Rumbeke), only postcode `code` if given; postcodes Recycle! doesn't serve are left out.
pub fn zipcode_rows(v: &serde_json::Value, code: Option<&str>) -> Vec<Zipcode> {
    let mut out = vec![];
    for z in items(v) {
        if z.get("available").and_then(|a| a.as_bool()) == Some(false) {
            continue;
        }
        let (Some(id), Some(c)) = (z.get("id").and_then(|x| x.as_str()), z.get("code").and_then(|x| x.as_str())) else { continue };
        if code.is_some_and(|w| w != c) {
            continue;
        }
        let municipality = model::Names::from_json(z.get("city").and_then(|c| c.get("names")));
        let mut names: Vec<model::Names> = z.get("names").and_then(|n| n.as_array()).map(|a| a.iter().map(|n| model::Names::from_json(Some(n))).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
        if names.is_empty() {
            names.push(municipality.clone());
        }
        let main = |n: &model::Names| !municipality.is_empty() && *n == municipality;
        names.sort_by_key(|n| (!main(n), crate::places::fold(&n.get())));
        names.dedup_by_key(|n| crate::places::fold(&n.get()));
        out.extend(names.into_iter().map(|city| Zipcode { id: id.to_string(), code: c.to_string(), city, municipality: municipality.clone() }));
    }
    // Sorted by postcode; a postcode's places stay together, its municipality first.
    out.sort_by(|a, b| a.code.cmp(&b.code));
    out
}

/// How well a row's place matches the name `q` (folded), in any of its languages.
fn row_rank(z: &Zipcode, q: &str) -> Option<u8> {
    z.city.0.values().filter_map(|n| crate::places::rank(&crate::places::fold(n), q)).min()
}

/// The rows of `rows` whose place matches the name `q`, best first; if none does (a hamlet Recycle!
/// doesn't list, a name in another language), the municipality's rows.
pub fn rows_named(rows: Vec<Zipcode>, q: &str) -> Vec<Zipcode> {
    let q = crate::places::fold(q);
    let mut hit: Vec<(u8, usize, Zipcode)> = rows.iter().enumerate().filter_map(|(i, z)| row_rank(z, &q).map(|r| (r, i, z.clone()))).collect();
    if hit.is_empty() {
        return rows.into_iter().filter(|z| z.municipality_line().is_empty()).collect();
    }
    hit.sort_by_key(|(r, i, _)| (*r, *i));
    hit.into_iter().map(|(_, _, z)| z).collect()
}

async fn zipcode_answer(code: String) -> anyhow::Result<serde_json::Value> {
    call(false, &format!("/zipcodes?q={}", enc(&code))).await
}

/// The postcode step's search: a postcode ("8800", "88"), a postcode with a place ("8800 Rumbeke") or
/// a place's name ("Rumbeke", "Liège"). The API only searches by number: names are looked up in the
/// bundled list of places (crate::places) first, then their postcodes (at most a few) asked of Recycle!.
pub async fn zipcodes(q: String) -> anyhow::Result<Vec<Zipcode>> {
    use crate::places::{self, Query};
    match places::parse(&q) {
        Query::Number(n) => Ok(zipcode_rows(&zipcode_answer(n).await?, None)),
        Query::CodeAndName(code, name) => {
            let rows = zipcode_rows(&zipcode_answer(code.clone()).await?, Some(&code));
            Ok(if places::fold(&name).is_empty() { rows } else { rows_named(rows, &name) })
        }
        Query::Name(name) => {
            let codes = places::lookup(&name, places::MAX_CODES);
            let tasks: Vec<_> = codes.iter().map(|c| tokio::spawn(zipcode_answer(c.clone()))).collect();
            let (mut hits, mut first_err) = (vec![], None);
            for (code, task) in codes.iter().zip(tasks) {
                match task.await? {
                    Ok(v) => hits.push((code.clone(), v)),
                    Err(e) => {
                        first_err.get_or_insert(e);
                    }
                }
            }
            if let (true, Some(e)) = (hits.is_empty(), first_err) {
                return Err(e);
            }
            Ok(name_rows(&hits, &name))
        }
    }
}

/// The rows for a name from the answers for its postcodes (in the order lookup ranked them): the
/// places that match it, the best matches first.
pub fn name_rows(answers: &[(String, serde_json::Value)], name: &str) -> Vec<Zipcode> {
    let q = crate::places::fold(name);
    let mut all: Vec<(u8, usize, Zipcode)> = vec![];
    for (i, (code, v)) in answers.iter().enumerate() {
        for z in rows_named(zipcode_rows(v, Some(code)), name) {
            all.push((row_rank(&z, &q).unwrap_or(4), i, z));
        }
    }
    all.sort_by_key(|(r, i, _)| (*r, *i));
    all.into_iter().map(|(_, _, z)| z).collect()
}

/// Streets in postcode `zipcode_id` matching `q`.
pub async fn streets(q: String, zipcode_id: String) -> anyhow::Result<Vec<Street>> {
    let v = call(true, &format!("/streets?q={}&zipcodes={}", enc(q.trim()), enc(&zipcode_id))).await?;
    let mut out: Vec<Street> = items(&v)
        .iter()
        .filter(|s| s.get("deleted").and_then(|d| d.as_bool()) != Some(true))
        .filter_map(|s| Some(Street { id: s.get("id")?.as_str()?.to_string(), name: model::Names::from_json(s.get("names").or(s.get("name"))) }))
        .collect();
    out.dedup_by(|a, b| a.id == b.id);
    Ok(out)
}

fn address_query(zipcode_id: &str, street_id: &str, house: &str) -> String {
    format!("zipcodeId={}&streetId={}&houseNumber={}", enc(zipcode_id), enc(street_id), enc(house.trim()))
}

/// The collections (and events) of an address from `from` to `until`, every page.
pub async fn collections(zipcode_id: String, street_id: String, house: String, from: Date, until: Date) -> anyhow::Result<(Vec<Collection>, BTreeMap<String, Fraction>)> {
    let mut all = vec![];
    let mut page = 1;
    loop {
        let v = call(false, &format!("/collections?{}&fromDate={}&untilDate={}&size=100&page={page}", address_query(&zipcode_id, &street_id, &house), from.iso(), until.iso())).await?;
        all.extend(items(&v));
        let pages = v.get("pages").and_then(|p| p.as_i64()).unwrap_or(1);
        if page >= pages || page >= 20 {
            break;
        }
        page += 1;
    }
    let mut fractions = BTreeMap::new();
    let c = model::collections_from(&all, &mut fractions);
    Ok((c, fractions))
}

/// The address's fractions with the sorting guide.
pub async fn guide(zipcode_id: String, street_id: String, house: String) -> anyhow::Result<Vec<GuideFraction>> {
    let v = call(false, &format!("/fractions?{}&size=100", address_query(&zipcode_id, &street_id, &house))).await?;
    let mut out: Vec<GuideFraction> = items(&v)
        .iter()
        .filter_map(|f| Some(GuideFraction { fraction: Fraction::from_json(f)?, nodes: f.get("variations").and_then(|x| x.as_array()).map(|a| a.iter().map(GuideNode::from_json).collect()).unwrap_or_default() }))
        .collect();
    out.sort_by_key(|g| g.fraction.name.get().to_lowercase());
    Ok(out)
}

/// The recycling parks for a postcode.
pub async fn parks(zipcode_id: String, lang: &'static str) -> anyhow::Result<Vec<Point>> {
    let v = call(false, &format!("/collection-points/recycling-parks?zipcode={}&size=100&language={lang}", enc(&zipcode_id))).await?;
    Ok(items(&v).iter().filter(|p| p.get("active").and_then(|a| a.as_bool()) != Some(false) && p.get("deleted").and_then(|a| a.as_bool()) != Some(true)).filter_map(Point::from_json).collect())
}

/// Other collection points of `type_id` in a box (south-west, north-east corners).
pub async fn points(type_id: &'static str, sw: (f64, f64), ne: (f64, f64)) -> anyhow::Result<Vec<Point>> {
    let v = call(false, &format!("/collection-points?bottomLeftLongitude={:.5}&bottomLeftLatitude={:.5}&topRightLongitude={:.5}&topRightLatitude={:.5}&size=200&types={type_id}", sw.1, sw.0, ne.1, ne.0)).await?;
    Ok(items(&v).iter().filter(|p| p.get("active").and_then(|a| a.as_bool()) != Some(false) && p.get("deleted").and_then(|a| a.as_bool()) != Some(true)).filter_map(Point::from_json).collect())
}

/// The waste company that collects at a postcode.
pub async fn organisation(zipcode_id: String) -> anyhow::Result<Option<Organisation>> {
    let v = call(false, &format!("/organisations/{}", enc(&zipcode_id))).await?;
    Ok(Organisation::from_json(&v))
}

/// A logo or picture from assets.recycleapp.be ("public/…png"): PNG or JPEG bytes.
pub async fn asset(path: String) -> anyhow::Result<Vec<u8>> {
    let ok = !path.is_empty() && path.len() < 300 && !path.contains("..") && path.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.@".contains(c));
    if !ok {
        return fail(0, "bad asset path");
    }
    let r = client().get(url(ASSETS, &format!("/{path}"))).send().await?;
    let (status, body) = body_of(r, MAX_IMAGE).await?;
    if !(200..300).contains(&status) {
        return fail(status, format!("HTTP {status}"));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(name: &str) -> serde_json::Value {
        let p = format!("{}/src/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
    }

    fn places(rows: &[Zipcode]) -> Vec<String> {
        rows.iter().map(|z| format!("{} {}", z.code, z.city.get_in("nl"))).collect()
    }

    #[test]
    fn every_place_of_a_postcode() {
        // The real answer for /zipcodes?q=8800: one postcode, four places.
        let rows = zipcode_rows(&answer("test-fixtures/zipcodes-8800.json"), None);
        assert_eq!(places(&rows), ["8800 Roeselare", "8800 Beveren", "8800 Oekene", "8800 Rumbeke"]);
        assert!(rows.iter().all(|z| z.id == "8800-36015"));
        assert_eq!(rows[0].municipality_line(), "");
        assert_eq!(rows[3].municipality.get_in("nl"), "Roeselare");
        assert_eq!(rows[0].city.get_in("fr"), "Roulers");
        // Gent: one place, the municipality.
        let gent = zipcode_rows(&answer("fuzz-fixtures/_api_fostplus_be_recyclecms_public_v1_zipcodes.json"), None);
        assert_eq!(places(&gent), ["9000 Gent"]);
        // A postcode Recycle! doesn't serve is left out; another postcode in the answer too when asked.
        let v: serde_json::Value = serde_json::from_str(r#"{"items":[{"id":"1000-21004","code":"1000","available":false,"names":[{"nl":"Brussel"}]},{"id":"8800-36015","code":"8800","names":[{"nl":"Rumbeke"}]}]}"#).unwrap();
        assert_eq!(places(&zipcode_rows(&v, None)), ["8800 Rumbeke"]);
        assert!(zipcode_rows(&v, Some("8000")).is_empty());
    }

    #[test]
    fn places_by_name() {
        let a = [("8800".to_string(), answer("test-fixtures/zipcodes-8800.json"))];
        let rumbeke = name_rows(&a, "rumbe");
        assert_eq!(places(&rumbeke), ["8800 Rumbeke"]);
        assert_eq!(rumbeke[0].municipality_line(), "Roeselare");
        assert_eq!(places(&name_rows(&a, "RUMBEKE")), ["8800 Rumbeke"]);
        // In another language: Roulers is Roeselare.
        assert_eq!(places(&name_rows(&a, "Roulers")), ["8800 Roeselare"]);
        // "e" is in every name: all, the ones that start with it first.
        assert_eq!(name_rows(&a, "oe").len(), 2);
        // A name Recycle! doesn't list for the postcode: the municipality.
        assert_eq!(places(&rows_named(zipcode_rows(&a[0].1, None), "Atlantis")), ["8800 Roeselare"]);
    }

    #[test]
    fn the_picked_place_sticks() {
        let rows = zipcode_rows(&answer("test-fixtures/zipcodes-8800.json"), None);
        let rumbeke = rows.iter().find(|z| z.city.get_in("nl") == "Rumbeke").unwrap();
        let street = Street { id: "https://data.vlaanderen.be/id/straatnaam-1".into(), name: model::Names::from_json(Some(&serde_json::json!({"nl": "Meensesteenweg"}))) };
        let a = crate::data::addresses::Address { id: "abc".into(), ..crate::data::addresses::Address::picked(rumbeke, &street, "1") };
        assert_eq!(a.city.get_in("nl"), "Rumbeke");
        assert_eq!(a.zipcode_id, "8800-36015");
        // Kept as it is in the file and in a backup.
        let back: crate::data::addresses::Address = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        let mut d = crate::data::addresses::Addresses::default();
        d.list.push(a.clone());
        let text = crate::data::backup::export(&d, &crate::data::prefs::Prefs::default(), "2026-12-15T12:00:00+01:00".into());
        assert_eq!(crate::data::backup::parse(&text).unwrap().addresses[0].city.get_in("nl"), "Rumbeke");
    }
}
