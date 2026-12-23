// SPDX-License-Identifier: GPL-3.0-only
//! What BinCtrl knows about each address: its collections (from two months back to a year ahead),
//! fractions, sorting guide, recycling parks and waste company. Kept in ~/.cache/binctrl (so it all
//! shows offline and at once on start) and fetched again when it's older than 12 hours (the guide
//! after a week) or when you ask.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::data::addresses::{self, Address};
use crate::data::prefs;
use crate::model::AddressData;
use crate::time::Date;
use crate::{api, rt};

/// Fetched again when older than this (when you look at it, or before a reminder).
pub const FRESH_SECS: i64 = 12 * 3600;
const GUIDE_SECS: i64 = 7 * 86400;
const PARKS_SECS: i64 = 86400;

#[derive(Clone, Debug, Default)]
pub struct State {
    pub data: Option<Rc<AddressData>>,
    pub loading: bool,
    /// The last refresh failed: why (what we had still shows).
    pub error: Option<String>,
}

thread_local! {
    static STATES: RefCell<HashMap<String, State>> = RefCell::new(HashMap::new());
    static WATCHERS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Widget>, Rc<dyn Fn(&str)>)>> = const { RefCell::new(Vec::new()) };
    static RUNNING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub fn dir() -> std::path::PathBuf {
    gtk::glib::user_cache_dir().join("binctrl")
}

fn file(id: &str) -> std::path::PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    dir().join("addresses").join(format!("{safe}.json"))
}

fn load_cached(id: &str) -> Option<AddressData> {
    std::fs::read(file(id)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save_cached(id: &str, d: &AddressData) {
    if let Ok(j) = serde_json::to_vec(d) {
        prefs::write_private(&file(id), &j);
    }
}

/// What's known for address `id` (the cached copy is read the first time).
pub fn state(id: &str) -> State {
    if let Some(s) = STATES.with(|s| s.borrow().get(id).cloned()) {
        return s;
    }
    let s = State { data: load_cached(id).map(Rc::new), ..Default::default() };
    STATES.with(|m| m.borrow_mut().insert(id.to_string(), s.clone()));
    s
}

pub fn data(id: &str) -> Option<Rc<AddressData>> {
    state(id).data
}

fn set(id: &str, f: impl FnOnce(&mut State)) {
    let _ = state(id);
    STATES.with(|m| {
        if let Some(s) = m.borrow_mut().get_mut(id) {
            f(s);
        }
    });
    let list: Vec<_> = WATCHERS.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(r, _)| r.upgrade().is_some());
        w.iter().map(|(_, f)| f.clone()).collect()
    });
    for f in list {
        f(id);
    }
}

/// Calls `f(address id)` whenever an address's data or state changes, while `owner` is alive.
pub fn watch(owner: &impl gtk::prelude::IsA<gtk::Widget>, f: impl Fn(&str) + 'static) {
    use gtk::prelude::*;
    let weak = owner.upcast_ref::<gtk::Widget>().downgrade();
    let slot = crate::ui::widgets::release_when_closed(owner.upcast_ref(), std::rc::Rc::new(f) as std::rc::Rc<dyn Fn(&str)>);
    WATCHERS.with(|w| {
        w.borrow_mut().push((
            weak,
            std::rc::Rc::new(move |x: &str| {
                // No borrow is held while it runs.
                let f = slot.borrow().clone();
                if let Some(f) = f {
                    f(x);
                }
            }),
        ))
    });
}

/// Forgets a removed address's data.
pub fn forget(id: &str) {
    let _ = std::fs::remove_file(file(id));
    STATES.with(|m| m.borrow_mut().remove(id));
}

/// Clears everything kept (Settings → "Clear saved data"), logos too.
pub fn clear_all() {
    let _ = std::fs::remove_dir_all(dir());
    STATES.with(|m| m.borrow_mut().clear());
    crate::logos::forget_all();
}

/// The dates fetched: the first of the month two months back to the end of the month a year ahead.
pub fn range(today: Date) -> (Date, Date) {
    (today.add_months(-2), today.add_months(13).add(-1))
}

pub fn is_stale(id: &str) -> bool {
    match state(id).data {
        Some(d) => crate::time::now() - d.fetched > FRESH_SECS || !d.covers(crate::time::today()) || !d.covers(crate::time::today().add(31)),
        None => true,
    }
}

/// Refreshes when stale (or always with `force`). `done(ok)` runs afterwards on the main thread.
pub fn refresh(id: &str, force: bool, done: impl FnOnce(bool) + 'static) {
    if !force && !is_stale(id) {
        done(true);
        return;
    }
    if RUNNING.with(|r| !r.borrow_mut().insert(id.to_string())) {
        done(true);
        return;
    }
    let id = id.to_string();
    set(&id, |s| s.loading = true);
    rt::spawn_local(async move {
        let r = match addresses::find(&id) {
            Some(a) => fetch(&a, data(&id), force).await,
            None => api::fail(0, crate::i18n::t("This address is gone")),
        };
        RUNNING.with(|r| r.borrow_mut().remove(&id));
        match r {
            Ok(d) => {
                save_cached(&id, &d);
                set(&id, |s| {
                    s.data = Some(Rc::new(d));
                    s.loading = false;
                    s.error = None;
                });
                done(true);
            }
            Err(e) => {
                let msg = api::humanize(&e);
                set(&id, |s| {
                    s.loading = false;
                    s.error = Some(msg);
                });
                done(false);
            }
        }
    });
}

/// Fetches what's due: always the collections, the guide after a week, the parks and the waste
/// company after a day (failures there keep the old ones).
async fn fetch(a: &Address, old: Option<Rc<AddressData>>, force: bool) -> anyhow::Result<AddressData> {
    let now = crate::time::now();
    let (from, until) = range(crate::time::today());
    let mut d = old.as_deref().cloned().unwrap_or_default();
    let want_guide = force || now - d.guide_fetched > GUIDE_SECS || d.guide.is_empty();
    let want_parks = force || now - d.parks_fetched > PARKS_SECS;
    let lang = crate::i18n::language();
    let (z, s, h) = (a.zipcode_id.clone(), a.street_id.clone(), a.house_number.clone());
    let (cols, guide, parks, org) = rt::run(async move {
        let cols = api::collections(z.clone(), s.clone(), h.clone(), from, until);
        let guide = async {
            if want_guide { Some(api::guide(z.clone(), s.clone(), h.clone()).await) } else { None }
        };
        let parks = async {
            if want_parks { Some(api::parks(z.clone(), lang).await) } else { None }
        };
        let org = async {
            if want_parks { Some(api::organisation(z.clone()).await) } else { None }
        };
        tokio::join!(cols, guide, parks, org)
    })
    .await;
    let (collections, fractions) = cols?;
    d.collections = collections;
    for (k, v) in fractions {
        d.fractions.insert(k, v);
    }
    d.fetched = now;
    d.from = from.iso();
    d.until = until.iso();
    if let Some(Ok(g)) = guide {
        for gf in &g {
            d.fractions.entry(gf.fraction.id.clone()).or_insert_with(|| gf.fraction.clone());
        }
        d.guide = g;
        d.guide_fetched = now;
    }
    if let Some(Ok(p)) = parks {
        d.parks = p;
        d.parks_fetched = now;
    }
    if let Some(Ok(o)) = org {
        d.organisation = o;
    }
    Ok(d)
}

/// For reminders: refreshes when stale and hands back the data (the kept copy when offline).
pub async fn fresh(id: &str) -> Option<Rc<AddressData>> {
    let (tx, rx) = async_channel::bounded::<bool>(1);
    refresh(id, false, move |ok| {
        let _ = tx.try_send(ok);
    });
    let _ = rx.recv().await;
    data(id)
}

/// Every fraction known from all your addresses, by id (for the reminder settings).
pub fn all_fractions() -> Vec<crate::model::Fraction> {
    let mut seen = std::collections::BTreeMap::new();
    for a in addresses::get().list {
        if let Some(d) = data(&a.id) {
            // Only fractions that are actually collected at the door.
            let collected: HashSet<&str> = d.collections.iter().map(|c| c.fraction.as_str()).collect();
            for id in d.fractions.keys().filter(|id| collected.contains(id.as_str()) && !seen.contains_key(*id)).cloned().collect::<Vec<_>>() {
                if let Some(f) = d.fraction_named(&id) {
                    seen.insert(id, f);
                }
            }
        }
    }
    let mut v: Vec<_> = seen.into_values().collect();
    v.sort_by_key(|f| f.name.get().to_lowercase());
    v
}
