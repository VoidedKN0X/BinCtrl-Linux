// SPDX-License-Identifier: GPL-3.0-only
//! Your addresses: add one in three steps (postcode, street, house number, as Recycle! knows them),
//! rename, reorder, remove, and turn reminders on or off for each.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::api::{self, Street, Zipcode};
use crate::data::addresses::{self, Address};
use crate::i18n::{f, t};
use crate::ui::widgets;
use crate::ui::window::Window;
use crate::{rt, store};

pub fn open(win: &Window) {
    let body = widgets::column();
    let (page, _) = widgets::page(t("Addresses"), &widgets::scroll(&body));
    let fill = {
        let (w, b) = (win.clone(), body.clone());
        move || {
            widgets::clear(&b);
            render(&w, &b);
        }
    };
    fill();
    addresses::watch(&body, fill);
    win.push(&page);
}

fn render(win: &Window, body: &gtk::Box) {
    let all = addresses::get();
    if all.list.is_empty() {
        let w = win.clone();
        body.append(&widgets::empty_with_button("bin-bin-symbolic", t("No address yet"), Some(t("Add your address to see when your waste is collected.")), t("Add your address"), move || open_add(&w)));
        return;
    }
    let g = widgets::Group::new(None).with_footer(t("The tabs show the address you pick at the top. Reminders come for every address that has them on."));
    let count = all.list.len();
    for (i, a) in all.list.iter().enumerate() {
        let r = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(&a.title())).subtitle(gtk::glib::markup_escape_text(&a.subtitle())).activatable(true).build();
        r.add_prefix(&widgets::row_tile(if a.id == all.selected { "object-select-symbolic" } else { "bin-bin-symbolic" }));
        let sw = gtk::Switch::builder().active(a.remind).valign(gtk::Align::Center).tooltip_text(t("Reminders")).build();
        {
            let id = a.id.clone();
            sw.connect_active_notify(move |s| {
                widgets::haptic(if s.is_active() { crate::haptic::ON } else { crate::haptic::OFF });
                addresses::set_remind(&id, s.is_active());
            });
        }
        let bell = gtk::Box::new(gtk::Orientation::Vertical, 0);
        bell.set_valign(gtk::Align::Center);
        bell.append(&gtk::Label::builder().label(t("Remind")).css_classes(["caption", "dim-label"]).build());
        bell.append(&sw);
        r.add_suffix(&bell);
        let mut items: Vec<(String, bool, Rc<dyn Fn()>)> = vec![];
        let (w, a2) = (win.clone(), a.clone());
        items.push((t("Rename").into(), false, Rc::new(move || rename(&w, &a2))));
        if i > 0 {
            let id = a.id.clone();
            items.push((t("Move up").into(), false, Rc::new(move || addresses::shift(&id, -1))));
        }
        if i + 1 < count {
            let id = a.id.clone();
            items.push((t("Move down").into(), false, Rc::new(move || addresses::shift(&id, 1))));
        }
        let (w, a2) = (win.clone(), a.clone());
        items.push((t("Remove").into(), true, Rc::new(move || {
            let (id, w2) = (a2.id.clone(), w.clone());
            widgets::confirm(&w, &f("Remove {address}?", &[("address", &a2.title())]), Some(t("Its calendar and reminders go too.")), t("Remove"), true, move || {
                if !addresses::remove(&id) {
                    w2.toast(t("This couldn't be saved. Is this phone's storage full?"));
                }
            });
        })));
        r.add_suffix(&widgets::menu_button(items));
        let (w, id) = (win.clone(), a.id.clone());
        r.connect_activated(move |_| {
            addresses::select(&id);
            w.pop_to_root();
            w.select_tab("upcoming");
        });
        g.add(&r);
    }
    body.append(&g.root);
    if count < addresses::MAX_ADDRESSES {
        let w = win.clone();
        let add = widgets::secondary(t("Add an address"), Some("list-add-symbolic"), move |_| open_add(&w));
        add.set_margin_start(20);
        add.set_margin_end(20);
        add.set_margin_top(12);
        body.append(&add);
    }
}

fn rename(win: &Window, a: &Address) {
    let id = a.id.clone();
    widgets::prompt(win, t("Rename"), Some(&f("Your own name for {address}, like \"Home\". Leave it empty for the street.", &[("address", &a.street_line())])), a.nickname.as_deref().unwrap_or(""), &a.street_line(), t("Save"), gtk::InputPurpose::FreeForm, move |s| {
        addresses::set_nickname(&id, Some(s.trim().chars().take(60).collect()));
    });
}

/// A search page: an entry, a hint, and the results as rows. `search(q)` gets the rows' data.
fn search_page<T: Clone + Send + 'static, F, Fut>(win: &Window, title: &str, step: &str, placeholder: &str, hint: &str, min: usize, purpose: gtk::InputPurpose, search: F, row: impl Fn(&T) -> (String, String) + 'static, pick: impl Fn(T) + 'static) -> gtk::SearchEntry
where
    F: Fn(String) -> Fut + 'static,
    Fut: std::future::Future<Output = anyhow::Result<Vec<T>>> + Send + 'static,
{
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.append(&gtk::Label::builder().label(step).xalign(0.0).css_classes(["ctrl-label", "group-title"]).margin_top(6).build());
    let entry = gtk::SearchEntry::builder().placeholder_text(placeholder).input_purpose(purpose).margin_start(20).margin_end(20).build();
    crate::ui::hint::fits(&entry);
    entry.update_property(&[gtk::accessible::Property::Label(placeholder)]);
    body.append(&entry);
    let status = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["tile-sub"]).margin_start(36).margin_end(36).label(hint).build();
    body.append(&status);
    let results = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list", "group-body"]).visible(false).build();
    body.append(&results);
    let (page, _) = widgets::page(title, &widgets::scroll(&body));
    let generation = Rc::new(RefCell::new(0u64));
    let (row, pick, search) = (Rc::new(row), Rc::new(pick), Rc::new(search));
    let run = {
        let (results, status, generation, hint) = (results.clone(), status.clone(), generation.clone(), hint.to_string());
        move |q: String| {
            let q = q.trim().to_string();
            *generation.borrow_mut() += 1;
            let gen_now = *generation.borrow();
            while let Some(c) = results.first_child() {
                results.remove(&c);
            }
            results.set_visible(false);
            if q.chars().count() < min {
                status.set_label(&hint);
                return;
            }
            status.set_label(t("Searching…"));
            let fut = search(q);
            let (results, status, generation, row, pick) = (results.clone(), status.clone(), generation.clone(), row.clone(), pick.clone());
            rt::spawn_local(async move {
                let r = rt::run(fut).await;
                if *generation.borrow() != gen_now {
                    return;
                }
                match r {
                    Ok(list) if list.is_empty() => status.set_label(t("Nothing found. Check the spelling.")),
                    Ok(list) => {
                        status.set_label("");
                        results.set_visible(true);
                        // For tests: with BINCTRL_ADD set, the first result is picked by itself.
                        if hook!("BINCTRL_ADD").is_ok() {
                            if let Some(first) = list.first().cloned() {
                                let pick = pick.clone();
                                gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || pick(first));
                            }
                        }
                        for item in list.into_iter().take(60) {
                            let (a, b) = row(&item);
                            let pick = pick.clone();
                            results.append(&widgets::nav_row(&a, Some(&b), None, move || pick(item.clone())));
                        }
                    }
                    Err(e) => status.set_label(&api::humanize(&e)),
                }
            });
        }
    };
    entry.set_search_delay(350);
    let r2 = run.clone();
    entry.connect_search_changed(move |e| r2(e.text().to_string()));
    entry.connect_activate(move |e| run(e.text().to_string()));
    win.push(&page);
    entry.grab_focus();
    entry
}

/// Step 1: the postcode or the town's name; one row per place of a postcode ("8800 Rumbeke").
pub fn open_add(win: &Window) {
    let w = win.clone();
    let e = search_page(
        win,
        t("Add an address"),
        t("Step 1 of 3 · Postcode"),
        t("Postcode or municipality"),
        t("Type your postcode (like 9000) or your municipality's name. Addresses and calendars come from Recycle! (Fost Plus)."),
        2,
        gtk::InputPurpose::FreeForm,
        |q| api::zipcodes(q),
        |z: &Zipcode| (format!("{} {}", z.code, z.city.get()), z.municipality_line()),
        move |z| open_street(&w, z),
    );
    // For tests: BINCTRL_ADD=9000/Veldstraat/1 fills the steps (picking the first result each time).
    if let Ok(v) = hook!("BINCTRL_ADD") {
        e.set_text(v.split('/').next().unwrap_or_default());
    }
}

/// Step 2: the street in that postcode.
fn open_street(win: &Window, z: Zipcode) {
    let w = win.clone();
    let z2 = z.clone();
    let zid = z.id.clone();
    let e = search_page(
        win,
        &format!("{} {}", z.code, z.city.get()),
        t("Step 2 of 3 · Street"),
        t("Street"),
        t("Type at least two letters of your street."),
        2,
        gtk::InputPurpose::FreeForm,
        move |q| api::streets(q, zid.clone()),
        |s: &Street| (s.name.get(), String::new()),
        move |s| open_number(&w, z2.clone(), s),
    );
    if let Some(s) = hook!("BINCTRL_ADD").ok().and_then(|v| v.split('/').nth(1).map(str::to_string)) {
        e.set_text(&s);
    }
}

/// Step 3: the house number, checked with Recycle! before it's added.
fn open_number(win: &Window, z: Zipcode, s: Street) {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.append(&gtk::Label::builder().label(t("Step 3 of 3 · House number")).xalign(0.0).css_classes(["ctrl-label", "group-title"]).margin_top(6).build());
    body.append(&gtk::Label::builder().label(format!("{}\n{} {}", s.name.get(), z.code, z.city.get())).xalign(0.0).wrap(true).css_classes(["title-3"]).margin_start(20).margin_end(20).build());
    let entry = gtk::Entry::builder().placeholder_text(t("House number")).input_purpose(gtk::InputPurpose::FreeForm).margin_start(20).margin_end(20).margin_top(8).activates_default(true).build();
    crate::ui::hint::fits(&entry);
    entry.update_property(&[gtk::accessible::Property::Label(t("House number"))]);
    body.append(&entry);
    let status = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["tile-sub"]).margin_start(36).margin_end(36).label(t("Collections can differ along a street, so the house number counts.")).build();
    body.append(&status);
    let name = gtk::Entry::builder().placeholder_text(t("Name (optional), like Home")).margin_start(20).margin_end(20).margin_top(8).build();
    crate::ui::hint::fits(&name);
    name.update_property(&[gtk::accessible::Property::Label(t("Name (optional), like Home"))]);
    body.append(&name);
    let remind = widgets::Group::new(None);
    let sw = widgets::switch_row(t("Reminders for this address"), Some(t("Set the times in Settings")), Some("alarm-symbolic"), addresses::get().list.is_empty() || addresses::get().list.iter().any(|a| a.remind), |_| {});
    remind.add(&sw);
    body.append(&remind.root);
    let w = win.clone();
    let (e2, st2, n2, sw2) = (entry.clone(), status.clone(), name.clone(), sw.clone());
    let busy = Rc::new(std::cell::Cell::new(false));
    let save = widgets::cta(t("Add address"), Some("list-add-symbolic"), move |b| {
        let house: String = e2.text().trim().chars().take(20).collect();
        if house.is_empty() {
            st2.set_label(t("Enter your house number."));
            e2.grab_focus();
            return;
        }
        if busy.replace(true) {
            return;
        }
        b.set_sensitive(false);
        st2.set_label(t("Checking with Recycle!…"));
        let a = Address {
            nickname: Some(n2.text().trim().chars().take(60).collect::<String>()).filter(|n| !n.is_empty()),
            remind: sw2.is_active(),
            ..Address::picked(&z, &s, &house)
        };
        let (w, st2, b, busy) = (w.clone(), st2.clone(), b.clone(), busy.clone());
        rt::spawn_local(async move {
            let today = crate::time::today();
            let (zi, si, h) = (a.zipcode_id.clone(), a.street_id.clone(), a.house_number.clone());
            let r = rt::run(async move { api::collections(zi, si, h, today, today.add(90)).await }).await;
            busy.set(false);
            b.set_sensitive(true);
            let add = {
                let w = w.clone();
                move |a: Address| {
                    let title = a.title();
                    let id = addresses::add(a);
                    store::refresh(&id, true, |_| {});
                    w.pop_to_root();
                    w.select_tab("upcoming");
                    w.toast(&f("Added {address}", &[("address", &title)]));
                }
            };
            match r {
                Ok((c, _)) if c.is_empty() => {
                    st2.set_label("");
                    widgets::confirm(&w, t("No collections found"), Some(t("Recycle! has no collections for this address in the coming three months. Is the house number right? You can add it anyway.")), t("Add anyway"), false, move || add(a.clone()));
                }
                Ok(_) => add(a),
                Err(e) => st2.set_label(&api::humanize(&e)),
            }
        });
    });
    save.set_margin_start(20);
    save.set_margin_end(20);
    save.set_margin_top(16);
    body.append(&save);
    let (page, _) = widgets::page(t("House number"), &widgets::scroll(&body));
    win.push(&page);
    let s2 = save.clone();
    entry.connect_activate(move |_| s2.emit_clicked());
    entry.grab_focus();
    if let Some(n) = hook!("BINCTRL_ADD").ok().and_then(|v| v.split('/').nth(2).map(str::to_string)) {
        entry.set_text(&n);
        // "…/save" adds it too.
        if hook!("BINCTRL_ADD").is_ok_and(|v| v.ends_with("/save")) {
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(2500), move || save.emit_clicked());
        }
    }
}
