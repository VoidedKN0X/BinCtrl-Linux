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
    B.get_or_init(|| std::env::var("BINCTRL_TEST_BASE").ok().filter(|s| s.starts_with("http://127.0.0.1") || s.starts_with("http://localhost"))).as_deref()
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        let mut b = reqwest::Client::builder().user_agent(USER_AGENT).connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(40)).redirect(reqwest::redirect::Policy::limited(3)).gzip(true);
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
            s if s >= 500 => t("Recycle! has a problem right now. Try again later.").to_string(),
            s => format!("HTTP {s}"),
        });
    }
    Ok(serde_json::from_slice(&body)?)
}

fn items(v: &serde_json::Value) -> Vec<serde_json::Value> {
    v.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default()
}

/// A postcode with its municipality ("9000 Gent").
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Zipcode {
    /// The API's id ("9000-44021").
    pub id: String,
    pub code: String,
    pub city: model::Names,
}

/// A street in a postcode.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Street {
    pub id: String,
    pub name: model::Names,
}

/// Postcodes and municipalities matching `q` ("9000", "Gent").
pub async fn zipcodes(q: String) -> anyhow::Result<Vec<Zipcode>> {
    let v = call(false, &format!("/zipcodes?q={}", enc(q.trim()))).await?;
    let mut out: Vec<Zipcode> = items(&v)
        .iter()
        .filter(|z| z.get("available").and_then(|a| a.as_bool()) != Some(false))
        .filter_map(|z| {
            let names = z.get("names").and_then(|n| n.as_array()).and_then(|a| a.first()).cloned();
            Some(Zipcode {
                id: z.get("id")?.as_str()?.to_string(),
                code: z.get("code")?.as_str()?.to_string(),
                city: model::Names::from_json(names.as_ref().or(z.get("city").and_then(|c| c.get("names")))),
            })
        })
        .collect();
    out.sort_by(|a, b| a.code.cmp(&b.code).then(a.city.get().cmp(&b.city.get())));
    Ok(out)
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
