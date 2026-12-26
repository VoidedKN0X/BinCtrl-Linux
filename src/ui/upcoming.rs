// SPDX-License-Identifier: GPL-3.0-only
//! Upcoming: the next collection large on top (with its fractions' logos), changes (moved for a
//! holiday, cancelled) in their own card, then every collection day of the coming weeks, and the
//! waste company's contact at the end.

use std::rc::Rc;

use adw::prelude::*;

use crate::data::{addresses, prefs};
use crate::i18n::{f, t};
use crate::logos;
use crate::model::{AddressData, Collection};
use crate::store;
use crate::time::{self, Date};
use crate::ui::widgets;
use crate::ui::window::Window;

pub fn tab(win: &Window) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&crate::ui::home::address_header(win));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_bottom(widgets::BOTTOM_CLEARANCE);
    outer.append(&widgets::scroll(&body));
    let fill = {
        let (w, b) = (win.clone(), body.clone());
        move || {
            widgets::clear(&b);
            render(&w, &b);
        }
    };
    fill();
    // Test hook: BINCTRL_REBUILD=<s> builds the list again every <s> seconds (memory checks).
    if let Some(secs) = hook!("BINCTRL_REBUILD").ok().and_then(|v| v.parse::<u32>().ok()) {
        let f2 = fill.clone();
        gtk::glib::timeout_add_seconds_local(secs, move || {
            f2();
            gtk::glib::ControlFlow::Continue
        });
    }
    let f2 = fill.clone();
    addresses::watch(&body, move || f2());
    let f2 = fill.clone();
    store::watch(&body, move |id| {
        if addresses::selected().is_some_and(|a| a.id == id) {
            f2()
        }
    });
    let f2 = fill.clone();
    prefs::watch(&body, move |_| f2());
    // The day changes at midnight.
    let last = std::cell::Cell::new(time::today());
    widgets::every(&body, 300, move || {
        if time::today() != last.get() {
            last.set(time::today());
            fill();
        }
    });
    outer.upcast()
}

/// No address yet, or nothing known for it: what to do.
pub fn empty_state(win: &Window, body: &gtk::Box) -> Option<(crate::data::addresses::Address, Rc<AddressData>)> {
    let Some(a) = addresses::selected() else {
        let w = win.clone();
        body.append(&widgets::empty_with_button("bin-bin-symbolic", t("No address yet"), Some(t("Add your address to see when your waste is collected. Collection data from Recycle! (Fost Plus), for every municipality in Belgium.")), t("Add your address"), move || crate::ui::addresses::open_add(&w)));
        return None;
    };
    let s = store::state(&a.id);
    match (&s.data, &s.error) {
        (Some(d), _) => Some((a, d.clone())),
        (None, Some(e)) => {
            let w = win.clone();
            body.append(&widgets::empty_with_button("dialog-warning-symbolic", t("Couldn't load the calendar"), Some(e), t("Try again"), move || crate::ui::home::refresh_selected(&w, true)));
            None
        }
        (None, None) => {
            body.append(&widgets::loading());
            None
        }
    }
}

/// "Moved to Wed 8 Apr · Public holiday", "Instead of Mon 6 Apr · Public holiday", "Cancelled".
pub fn change_note(c: &Collection) -> Option<String> {
    let why = c.reason.get();
    let with_why = |s: String| if why.is_empty() { s } else { format!("{s} · {why}") };
    if let Some(to) = &c.moved_to {
        return Some(match Date::parse(to) {
            Some(d) => with_why(f("Moved to {day}", &[("day", &time::date_label(d))])),
            None => with_why(t("Cancelled").to_string()),
        });
    }
    if let Some(from) = &c.moved_from {
        return Some(match Date::parse(from) {
            Some(d) => with_why(f("Instead of {day}", &[("day", &time::date_label(d))])),
            None => with_why(t("Changed").to_string()),
        });
    }
    None
}

/// One collection as a row: the fraction's badge, its name and what changed (cancelled ones struck
/// through). Events have an info badge; tapping one shows it.
pub fn collection_row(win: &Window, d: &AddressData, c: &Collection) -> gtk::Widget {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    row.add_css_class("collection-row");
    let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
    names.set_valign(gtk::Align::Center);
    names.set_hexpand(true);
    if let Some(e) = &c.event {
        let i = gtk::Image::builder().icon_name("dialog-information-symbolic").pixel_size(20).css_classes(["row-tile", "event-tile"]).valign(gtk::Align::Center).build();
        i.set_size_request(40, 40);
        row.append(&i);
        names.append(&gtk::Label::builder().label(e.title.get()).xalign(0.0).wrap(true).css_classes(["fraction-name"]).build());
        let intro = e.introduction.get();
        if !intro.is_empty() {
            names.append(&gtk::Label::builder().label(intro).xalign(0.0).wrap(true).lines(if crate::ui::widgets::large_text() { 6 } else { 2 }).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
        }
        row.append(&names);
        let (w, e) = (win.clone(), e.clone());
        let b = widgets::row_button(&row, move || show_event(&w, &e));
        return b.upcast();
    }
    let fr = d.fraction(&c.fraction).cloned().unwrap_or_default();
    row.append(&logos::badge(&fr, 40));
    let name = gtk::Label::builder().label(fr.name.get()).xalign(0.0).wrap(true).css_classes(["fraction-name"]).build();
    if c.is_cancelled() {
        name.add_css_class("strike");
        name.add_css_class("dim-label");
    }
    names.append(&name);
    if let Some(note) = change_note(c) {
        let l = gtk::Label::builder().label(note).xalign(0.0).wrap(true).css_classes(["tile-sub", "changed-text"]).build();
        names.append(&l);
    }
    row.append(&names);
    if c.is_changed() {
        row.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").css_classes(["changed-text"]).valign(gtk::Align::Center).build());
    }
    row.upcast()
}

/// An event's details: title, introduction, description and its link.
pub fn show_event(win: &Window, e: &crate::model::Event) {
    let body = [e.introduction.get(), e.description.get()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
    let d = adw::AlertDialog::new(Some(&e.title.get()), Some(&crate::ui::guide::plain(&body)));
    d.add_response("close", t("Close"));
    let link = e.link.get();
    if link.starts_with("https://") || link.starts_with("http://") {
        d.add_response("more", t("More info"));
        d.set_response_appearance("more", adw::ResponseAppearance::Suggested);
    }
    d.set_close_response("close");
    let w = win.clone();
    d.connect_response(None, move |_, r| {
        if r == "more" {
            widgets::open_url(&w, &link);
        }
    });
    d.present(Some(win.widget()));
}

fn visible(c: &Collection, p: &prefs::Prefs) -> bool {
    !c.is_event() || p.show_events
}

fn render(win: &Window, body: &gtk::Box) {
    let Some((a, d)) = empty_state(win, body) else { return };
    let p = prefs::load();
    let today = time::today();
    let end = today.add(7 * p.upcoming_weeks as i64);
    let days: Vec<Date> = d.days_from(today).into_iter().filter(|day| *day <= end).filter(|day| d.on(*day).iter().any(|c| visible(c, &p))).collect();

    // The next collection, large.
    let next = days.iter().copied().find(|day| d.on(*day).iter().any(|c| !c.is_cancelled() && !c.is_event()));
    if let Some(day) = next {
        body.append(&hero(&d, day, today));
    } else if days.is_empty() {
        let msg = if d.collections.is_empty() { t("Recycle! has no collections for this address. Check the house number, or ask your municipality.") } else { t("Nothing in the coming weeks.") };
        body.append(&widgets::empty("bin-bin-symbolic", t("No collections"), Some(msg)));
    }

    // Changes in the coming weeks.
    let changes: Vec<&Collection> = d.collections.iter().filter(|c| c.is_changed() && c.day().is_some_and(|x| x >= today && x <= end)).filter(|c| !(c.moved_from.is_some() && d.collections.iter().any(|o| o.moved_to.as_deref() == Some(c.date.as_str()) && o.fraction == c.fraction))).collect();
    if !changes.is_empty() {
        let g = widgets::Group::new(Some(t("Changes")));
        g.root.add_css_class("changes-group");
        for c in changes {
            let fr = d.fraction(&c.fraction).cloned().unwrap_or_default();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
            row.add_css_class("collection-row");
            row.append(&logos::badge(&fr, 32));
            let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
            names.set_hexpand(true);
            let from = c.day().map(time::date_label).unwrap_or_default();
            let line = match (&c.moved_to, &c.moved_from) {
                (Some(to), _) => match Date::parse(to) {
                    Some(t2) => format!("{from} → {}", time::date_label(t2)),
                    None => f("{day}: cancelled", &[("day", &from)]),
                },
                (_, Some(fr2)) => match Date::parse(fr2) {
                    Some(f2) => format!("{} → {from}", time::date_label(f2)),
                    None => from.clone(),
                },
                _ => from.clone(),
            };
            names.append(&gtk::Label::builder().label(format!("{} · {line}", fr.name.get())).xalign(0.0).wrap(true).css_classes(["fraction-name"]).build());
            let why = c.reason.get();
            if !why.is_empty() {
                names.append(&gtk::Label::builder().label(why).xalign(0.0).wrap(true).css_classes(["tile-sub", "changed-text"]).build());
            }
            row.append(&names);
            let day = c.day().unwrap_or(today);
            let b = widgets::row_button(&row, move || {
                if let Some(w) = Window::current() {
                    w.select_tab("calendar");
                    crate::ui::calendar::show_day(day);
                }
            });
            g.add(&b);
        }
        body.append(&g.root);
    }

    // Every day of the coming weeks.
    for day in days.iter().copied().filter(|x| Some(*x) != next) {
        let items: Vec<&Collection> = d.on(day).into_iter().filter(|c| visible(c, &p)).collect();
        let title = if day.days() - today.days() < 7 { format!("{} · {}", time::relative_day(day, today), time::date_label(day)) } else { time::date_long(day) };
        let g = widgets::Group::new(Some(&title));
        for c in items {
            g.add(&collection_row(win, &d, c));
        }
        body.append(&g.root);
    }
    if !days.is_empty() {
        let w = win.clone();
        let more = widgets::link_button(t("The whole calendar"), move || w.select_tab("calendar"));
        more.set_margin_start(14);
        more.set_margin_top(6);
        body.append(&more);
    }

    if let Some(o) = &d.organisation {
        body.append(&organisation_group(win, o).root);
    }
    let _ = a;
}

/// The next collection: "Tomorrow", the date, the fractions with their logos.
fn hero(d: &AddressData, day: Date, today: Date) -> gtk::Widget {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.append(&widgets::label(t("Next collection")));
    let when = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    when.append(&gtk::Label::builder().label(time::relative_day(day, today)).xalign(0.0).wrap(true).css_classes(["hero-day"]).build());
    b.append(&when);
    let sub = if day.days() - today.days() >= 2 { format!("{} · {}", time::date_long(day), time::in_days(day.days() - today.days())) } else { time::date_long(day) };
    b.append(&gtk::Label::builder().label(sub).xalign(0.0).wrap(true).css_classes(["tile-sub"]).build());
    let list = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(1).max_children_per_line(2).column_spacing(10).row_spacing(10).homogeneous(false).margin_top(10).build();
    for c in d.on(day).into_iter().filter(|c| !c.is_cancelled() && !c.is_event()) {
        let fr = d.fraction(&c.fraction).cloned().unwrap_or_default();
        let item = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        item.append(&logos::badge(&fr, 44));
        let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
        names.set_valign(gtk::Align::Center);
        names.append(&gtk::Label::builder().label(fr.name.get()).xalign(0.0).wrap(true).css_classes(["hero-fraction"]).build());
        if let Some(n) = change_note(c) {
            names.append(&gtk::Label::builder().label(n).xalign(0.0).wrap(true).css_classes(["tile-sub", "changed-text"]).build());
        }
        item.append(&names);
        list.append(&item);
    }
    b.append(&list);
    let c = widgets::card(&b, true);
    c.add_css_class("hero-card");
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.set_margin_top(4);
    c.upcast()
}

/// The waste company: who collects here, and where to call when your waste wasn't collected.
pub fn organisation_group(win: &Window, o: &crate::model::Organisation) -> widgets::Group {
    let g = widgets::Group::new(Some(t("Your waste company")));
    let url = o.url.get();
    {
        let (w, u) = (win.clone(), url.clone());
        let r = if u.starts_with("http") { widgets::nav_row(&o.name, Some(&u.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string()), Some("web-browser-symbolic"), move || widgets::open_url(&w, &u)) } else { widgets::row(&o.name, None, Some("web-browser-symbolic")) };
        g.add(&r);
    }
    let nc = o.not_collected_url.get();
    if !o.phone.is_empty() || nc.starts_with("http") {
        let sub = [o.phone.clone(), o.phone_info.get()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let (w, u, phone) = (win.clone(), nc.clone(), o.phone.clone());
        g.add(&widgets::nav_row(t("Waste not collected?"), Some(&sub), Some("call-start-symbolic"), move || {
            if u.starts_with("http") {
                widgets::open_url(&w, &u);
            } else if !phone.is_empty() {
                let digits: String = phone.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
                widgets::open_url(&w, &format!("tel:{digits}"));
            }
        }));
        if !o.phone.is_empty() && nc.starts_with("http") {
            let (w, phone) = (win.clone(), o.phone.clone());
            g.add(&widgets::nav_row(&f("Call {phone}", &[("phone", &o.phone)]), None, Some("call-start-symbolic"), move || {
                let digits: String = phone.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
                widgets::open_url(&w, &format!("tel:{digits}"));
            }));
        }
    }
    g
}
