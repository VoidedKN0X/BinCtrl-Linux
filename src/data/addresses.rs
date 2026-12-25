// SPDX-License-Identifier: GPL-3.0-only
//! Your addresses: postcode, street and house number as Recycle! knows them, in your order, with
//! your own name for each ("Home", "Mum's"). Kept in ~/.config/binctrl/addresses.json (only readable
//! by you).

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::model::Names;

pub const MAX_ADDRESSES: usize = 12;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Address {
    pub id: String,
    /// The API's postcode id ("9000-44021"), the postcode and the municipality.
    pub zipcode_id: String,
    pub zipcode: String,
    pub city: Names,
    pub street_id: String,
    pub street: Names,
    pub house_number: String,
    /// Your own name for it ("Home").
    pub nickname: Option<String>,
    /// Reminders for this address.
    pub remind: bool,
}

impl Address {
    /// A new address at the place picked in the postcode step ("8800 Rumbeke"): that place's name is
    /// what it shows, not the postcode's first.
    pub fn picked(z: &crate::api::Zipcode, s: &crate::api::Street, house: &str) -> Address {
        Address { zipcode_id: z.id.clone(), zipcode: z.code.clone(), city: z.city.clone(), street_id: s.id.clone(), street: s.name.clone(), house_number: house.to_string(), ..Default::default() }
    }
    /// "Veldstraat 1".
    pub fn street_line(&self) -> String {
        format!("{} {}", self.street.get(), self.house_number).trim().to_string()
    }
    /// "9000 Gent".
    pub fn city_line(&self) -> String {
        format!("{} {}", self.zipcode, self.city.get()).trim().to_string()
    }
    pub fn title(&self) -> String {
        if let Some(n) = self.nickname.as_deref().filter(|n| !n.trim().is_empty()) {
            return n.to_string();
        }
        self.street_line()
    }
    /// The full address, or the street and town under your name for it.
    pub fn subtitle(&self) -> String {
        if self.nickname.as_deref().is_some_and(|n| !n.trim().is_empty()) {
            format!("{}, {}", self.street_line(), self.city_line())
        } else {
            self.city_line()
        }
    }
    pub fn same_place(&self, o: &Address) -> bool {
        self.zipcode_id == o.zipcode_id && self.street_id == o.street_id && self.house_number.trim().eq_ignore_ascii_case(o.house_number.trim())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Addresses {
    pub list: Vec<Address>,
    /// The address the tabs show.
    pub selected: String,
}

fn path() -> std::path::PathBuf {
    crate::data::prefs::dir().join("addresses.json")
}

thread_local! {
    static CACHE: RefCell<Option<Addresses>> = const { RefCell::new(None) };
    static WATCHERS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Widget>, Rc<dyn Fn()>)>> = const { RefCell::new(Vec::new()) };
}

pub fn read_file() -> Addresses {
    let (mut a, state) = crate::intact::load_checked::<Addresses>(&path());
    if state == crate::intact::State::Damaged {
        // An address of which the rest is gone finds nothing any more.
        a.list.retain(|x| !x.id.is_empty());
        if let Ok(j) = serde_json::to_vec_pretty(&a) {
            crate::data::prefs::write_private(&path(), &j);
        }
    }
    a
}

/// The addresses are there, but can't be read: an empty list isn't what was saved.
pub fn unreadable() -> bool {
    crate::intact::load_checked::<Addresses>(&path()).1.suspect()
}

pub fn get() -> Addresses {
    if let Some(p) = CACHE.with(|c| c.borrow().clone()) {
        return p;
    }
    let p = read_file();
    CACHE.with(|c| c.replace(Some(p.clone())));
    p
}

pub fn update(f: impl FnOnce(&mut Addresses)) -> Addresses {
    let mut p = get();
    f(&mut p);
    p.list.truncate(MAX_ADDRESSES);
    if !p.list.iter().any(|x| x.id == p.selected) {
        p.selected = p.list.first().map(|x| x.id.clone()).unwrap_or_default();
    }
    if let Ok(j) = serde_json::to_vec_pretty(&p) {
        crate::data::prefs::write_private(&path(), &j);
    }
    CACHE.with(|c| c.replace(Some(p.clone())));
    let list: Vec<_> = WATCHERS.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(r, _)| r.upgrade().is_some());
        w.iter().map(|(_, f)| f.clone()).collect()
    });
    for f in list {
        f();
    }
    crate::remind::apply();
    p
}

/// Calls `f` after every change while `owner` is alive.
pub fn watch(owner: &impl gtk::prelude::IsA<gtk::Widget>, f: impl Fn() + 'static) {
    use gtk::prelude::*;
    let weak = owner.upcast_ref::<gtk::Widget>().downgrade();
    let slot = crate::ui::widgets::release_when_closed(owner.upcast_ref(), std::rc::Rc::new(f) as std::rc::Rc<dyn Fn()>);
    WATCHERS.with(|w| {
        w.borrow_mut().push((
            weak,
            std::rc::Rc::new(move || {
                // No borrow is held while it runs.
                let f = slot.borrow().clone();
                if let Some(f) = f {
                    f();
                }
            }),
        ))
    });
}

pub fn find(id: &str) -> Option<Address> {
    get().list.into_iter().find(|p| p.id == id)
}

/// The address the tabs show.
pub fn selected() -> Option<Address> {
    let p = get();
    p.list.iter().find(|x| x.id == p.selected).or(p.list.first()).cloned()
}

pub fn select(id: &str) {
    let id = id.to_string();
    update(|p| p.selected = id);
}

/// A new id: 12 random letters and digits.
pub fn new_id() -> String {
    use rand::Rng;
    const A: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut r = rand::thread_rng();
    (0..12).map(|_| A[r.gen_range(0..A.len())] as char).collect()
}

/// Adds an address (or shows the one already there) and selects it. Returns its id.
pub fn add(mut a: Address) -> String {
    if let Some(old) = get().list.iter().find(|x| x.same_place(&a)) {
        let id = old.id.clone();
        select(&id);
        return id;
    }
    if a.id.is_empty() {
        a.id = new_id();
    }
    let id = a.id.clone();
    update(|p| {
        p.list.push(a);
        p.selected = id.clone();
    });
    id
}

/// False: it couldn't be deleted from the disk, so it is still there (it would be back at the next start).
#[must_use]
pub fn remove(id: &str) -> bool {
    let mut left = get();
    left.list.retain(|x| x.id != id);
    if !serde_json::to_vec_pretty(&left).is_ok_and(|j| crate::data::prefs::write_private(&path(), &j)) {
        return false;
    }
    update(|p| p.list.retain(|x| x.id != id));
    crate::store::forget(id);
    true
}

/// Moves an address up (-1) or down (+1).
pub fn shift(id: &str, by: i32) {
    let id = id.to_string();
    update(|p| {
        let Some(i) = p.list.iter().position(|x| x.id == id) else { return };
        let j = i as i32 + by;
        if j < 0 || j as usize >= p.list.len() {
            return;
        }
        p.list.swap(i, j as usize);
    });
}

pub fn set_nickname(id: &str, name: Option<String>) {
    let id = id.to_string();
    update(|p| {
        if let Some(x) = p.list.iter_mut().find(|x| x.id == id) {
            x.nickname = name.filter(|n| !n.trim().is_empty());
        }
    });
}

pub fn set_remind(id: &str, on: bool) {
    let id = id.to_string();
    update(|p| {
        if let Some(x) = p.list.iter_mut().find(|x| x.id == id) {
            x.remind = on;
        }
    });
}
