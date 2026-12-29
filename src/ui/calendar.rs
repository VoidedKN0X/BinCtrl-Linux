// SPDX-License-Identifier: GPL-3.0-only
//! Calendar: a month at a time, each day with a dot in the colour of every fraction collected (a
//! warning mark on changed days), the chosen day's collections below, the month's fractions as a
//! legend, and the calendar as an .ics file for a calendar app.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::data::{addresses, prefs};
use crate::i18n::{f, t};
use crate::logos;
use crate::store;
use crate::time::{self, Date};
use crate::ui::widgets;
use crate::ui::window::Window;

thread_local! {
    static SHOW_DAY: RefCell<Option<Rc<dyn Fn(Date)>>> = const { RefCell::new(None) };
}

/// Shows `day` (its month, selected).
pub fn show_day(day: Date) {
    if let Some(f) = SHOW_DAY.with(|s| s.borrow().clone()) {
        f(day);
    }
}

pub fn tab(win: &Window) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&crate::ui::home::address_header(win));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_bottom(widgets::BOTTOM_CLEARANCE);
    outer.append(&widgets::scroll(&body));
    let month = Rc::new(Cell::new(time::today().first_of_month()));
    let selected = Rc::new(Cell::new(time::today()));
    let fill: Rc<dyn Fn()> = {
        let (w, b, m, s) = (win.clone(), body.clone(), month.clone(), selected.clone());
        Rc::new(move || {
            widgets::clear(&b);
            render(&w, &b, &m, &s);
        })
    };
    fill();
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
    let (m, s, f2) = (month.clone(), selected.clone(), fill.clone());
    SHOW_DAY.with(|x| {
        x.replace(Some(Rc::new(move |d: Date| {
            m.set(d.first_of_month());
            s.set(d);
            f2();
        })))
    });
    outer.upcast()
}

fn render(win: &Window, body: &gtk::Box, month: &Rc<Cell<Date>>, selected: &Rc<Cell<Date>>) {
    let Some((a, d)) = crate::ui::upcoming::empty_state(win, body) else { return };
    let p = prefs::load();
    let today = time::today();
    let (lo, hi) = (Date::parse(&d.from).unwrap_or(today).first_of_month(), Date::parse(&d.until).unwrap_or(today));
    let m = month.get();
    let refill = {
        let (w, b, mo, s) = (win.clone(), body.clone(), month.clone(), selected.clone());
        move || {
            let (w, b, mo, s) = (w.clone(), b.clone(), mo.clone(), s.clone());
            gtk::glib::idle_add_local_once(move || {
                widgets::clear(&b);
                render(&w, &b, &mo, &s);
            });
        }
    };

    // Month and the arrows.
    let nav = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    nav.set_margin_start(20);
    nav.set_margin_end(20);
    nav.set_margin_top(4);
    // At large text "Today" goes under the month's name instead of pushing the arrows off the screen.
    let head = adw::WrapBox::builder().child_spacing(8).line_spacing(4).justify(adw::JustifyMode::Spread).justify_last_line(true).hexpand(true).valign(gtk::Align::Center).build();
    head.append(&gtk::Label::builder().label(time::month_title(m)).xalign(0.0).wrap(true).css_classes(["month-title"]).build());
    nav.append(&head);
    if m != today.first_of_month() {
        let (mo, s, r) = (month.clone(), selected.clone(), refill.clone());
        let tb = widgets::secondary(t("Today"), None, move |_| {
            mo.set(today.first_of_month());
            s.set(today);
            r();
        });
        tb.set_valign(gtk::Align::Center);
        tb.set_halign(gtk::Align::Start);
        head.append(&tb);
    }
    let prev = widgets::square_button("go-previous-symbolic", t("Previous month"), {
        let (mo, s, r) = (month.clone(), selected.clone(), refill.clone());
        move |_| {
            let n = mo.get().add_months(-1);
            mo.set(n);
            s.set(n);
            r();
        }
    });
    prev.set_sensitive(m > lo);
    let next = widgets::square_button("go-next-symbolic", t("Next month"), {
        let (mo, s, r) = (month.clone(), selected.clone(), refill.clone());
        move |_| {
            let n = mo.get().add_months(1);
            mo.set(n);
            s.set(n);
            r();
        }
    });
    next.set_sensitive(m.add_months(1) <= hi);
    nav.append(&prev);
    nav.append(&next);
    body.append(&nav);

    // Swipe left and right for the next and previous month.
    // (Before the days: each is a button, and takes the finger for itself when it's let go.)
    let swipe = gtk::GestureSwipe::new();
    swipe.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (mo, s, r) = (month.clone(), selected.clone(), refill.clone());
        swipe.connect_swipe(move |g, vx, vy| {
            if vx.abs() < 600.0 || vx.abs() < vy.abs() * 1.5 {
                return;
            }
            let n = mo.get().add_months(if vx < 0.0 { 1 } else { -1 });
            if n < lo || n > hi {
                return;
            }
            g.set_state(gtk::EventSequenceState::Claimed);
            mo.set(n);
            s.set(n);
            r();
        });
    }

    // The grid: weekdays, then 5 or 6 weeks from Monday.
    let grid = gtk::Grid::builder().column_homogeneous(true).row_spacing(4).column_spacing(2).margin_start(10).margin_end(10).margin_top(10).margin_bottom(4).build();
    grid.add_controller(swipe);
    for wd in 1..=7 {
        grid.attach(&gtk::Label::builder().label(time::weekday_short(wd)).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(if crate::ui::widgets::large_text() { vec!["weekday-head", "small"] } else { vec!["weekday-head"] }).build(), wd - 1, 0, 1, 1);
    }
    let first = m.first_of_month();
    let start = first.add(-(first.weekday() as i64 - 1));
    let days_in = time::days_in_month(m.y, m.m) as i64;
    let weeks = ((first.weekday() as i64 - 1 + days_in) + 6) / 7;
    let sel = selected.get();
    for i in 0..weeks * 7 {
        let day = start.add(i);
        let inside = day.m == m.m;
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 3);
        cell.set_halign(gtk::Align::Center);
        let num = gtk::Label::builder().label(day.d.to_string()).css_classes(["day-num"]).build();
        cell.append(&num);
        let dots = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        dots.set_halign(gtk::Align::Center);
        dots.set_size_request(-1, 7);
        let items = d.on(day);
        let mut n = 0;
        let mut changed = false;
        for c in &items {
            if c.is_changed() {
                changed = true;
            }
            if c.is_cancelled() || (c.is_event() && !p.show_events) || n >= 4 {
                continue;
            }
            let dot = gtk::Box::builder().width_request(7).height_request(7).css_classes(["day-dot"]).build();
            match c.event {
                Some(_) => dot.add_css_class("event-dot"),
                None => dot.add_css_class(&logos::color_class(&d.fraction(&c.fraction).map(|f| f.color.clone()).unwrap_or_default())),
            }
            dots.append(&dot);
            n += 1;
        }
        cell.append(&dots);
        let b = gtk::Button::builder().child(&cell).css_classes(["day-cell"]).build();
        if !inside {
            b.add_css_class("outside");
        }
        if day == today {
            b.add_css_class("today");
        }
        if day == sel {
            b.add_css_class("selected");
        }
        if changed {
            b.add_css_class("changed");
        }
        let label = if items.is_empty() { time::date_long(day) } else { format!("{}: {}", time::date_long(day), items.iter().filter_map(|c| d.fraction(&c.fraction).map(|f| f.name.get())).collect::<Vec<_>>().join(", ")) };
        b.update_property(&[gtk::accessible::Property::Label(&label)]);
        let (mo, s, r) = (month.clone(), selected.clone(), refill.clone());
        b.connect_clicked(move |_| {
            widgets::haptic(crate::haptic::TOUCH);
            if day.first_of_month() != mo.get() && day >= lo && day <= hi {
                mo.set(day.first_of_month());
            }
            s.set(day);
            r();
        });
        grid.attach(&b, (i % 7) as i32, (i / 7 + 1) as i32, 1, 1);
    }
    let gc = widgets::card(&grid, false);
    gc.set_margin_start(20);
    gc.set_margin_end(20);
    gc.set_margin_top(8);
    body.append(&gc);

    // The chosen day.
    if sel.first_of_month() == m {
        let items: Vec<_> = d.on(sel).into_iter().filter(|c| !c.is_event() || p.show_events).collect();
        let title = match sel.days() - today.days() {
            -1..=1 => format!("{} · {}", time::relative_day(sel, today), time::date_long(sel)),
            _ => time::date_long(sel),
        };
        let g = widgets::Group::new(Some(&title));
        if items.is_empty() {
            g.add(&widgets::row(t("Nothing collected"), None, Some("object-select-symbolic")));
        }
        for c in items {
            g.add(&crate::ui::upcoming::collection_row(win, &d, c));
        }
        body.append(&g.root);
    }

    // The month's fractions.
    let mut seen: Vec<String> = vec![];
    for c in &d.collections {
        if c.day().is_some_and(|x| x.first_of_month() == m) && !c.is_event() && !seen.contains(&c.fraction) {
            seen.push(c.fraction.clone());
        }
    }
    if !seen.is_empty() {
        let lg = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(if crate::ui::widgets::large_text() { 1 } else { 2 }).max_children_per_line(3).column_spacing(8).row_spacing(8).build();
        let list: Vec<_> = seen.iter().filter_map(|id| d.fraction_named(id)).collect();
        for c in crate::doubles::choices(&list, |_| String::new()) {
            let n = d.collections.iter().filter(|x| c.ids.contains(&x.fraction) && !x.is_cancelled() && x.day().is_some_and(|x| x.first_of_month() == m)).count();
            let item = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            item.append(&logos::badge(&c.fraction, 24));
            let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
            names.append(&gtk::Label::builder().label(format!("{} ({n})", c.fraction.name.get())).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(if crate::ui::widgets::large_text() { 6 } else { 2 }).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["legend-label"]).build());
            if let Some(a) = &c.apart {
                names.append(&gtk::Label::builder().label(a).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(if crate::ui::widgets::large_text() { 6 } else { 2 }).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
            }
            item.append(&names);
            lg.append(&item);
        }
        let g = widgets::Group::new(Some(t("This month")));
        let c = widgets::card(&lg, true);
        g.root.remove(&g.list);
        g.root.insert_child_after(&c, g.root.first_child().as_ref());
        c.set_margin_start(20);
        c.set_margin_end(20);
        body.append(&g.root);
    }

    // The calendar in a calendar app.
    let g = widgets::Group::new(Some(t("Your calendar app"))).with_footer(t("Every collection from today on, as all-day events. Adding it again later skips the ones already there."));
    let (w, a2) = (win.clone(), a.clone());
    g.add(&widgets::nav_row(t("Add to calendar"), Some(t("Opens the collections in your calendar app (DateCtrl) to import")), Some("appointment-new-symbolic"), move || add_to_calendar(&w, &a2)));
    let (w, a2) = (win.clone(), a.clone());
    g.add(&widgets::nav_row(t("Export as .ics file"), None, Some("document-save-symbolic"), move || export_ics(&w, &a2)));
    body.append(&g.root);
}

fn ics_text(a: &crate::data::addresses::Address) -> Option<String> {
    let d = store::data(&a.id)?;
    let p = prefs::load();
    Some(crate::ics::build(a, &d, time::today(), p.show_events, &crate::ics::stamp_now()))
}

fn file_name(a: &crate::data::addresses::Address) -> String {
    let base: String = a.title().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("binctrl-{}.ics", base.trim_matches('-'))
}

/// Saves the .ics where you pick.
pub fn export_ics(win: &Window, a: &crate::data::addresses::Address) {
    let Some(text) = ics_text(a) else { return };
    let fd = gtk::FileDialog::builder().initial_name(file_name(a)).build();
    crate::ui::lock::expect_return();
    let w = win.clone();
    fd.save(Some(win.widget()), gtk::gio::Cancellable::NONE, move |r| {
        let Ok(file) = r else { return };
        let Some(path) = file.path() else { return };
        w.toast(if crate::data::save_as::write(&path, text.as_bytes()).is_ok() { t("Saved") } else { t("Couldn't write the file") });
    });
}

/// Hands the .ics to the calendar app (DateCtrl when it's installed, else the default for
/// text/calendar), which shows what's in it and imports it into the calendar you pick.
pub fn add_to_calendar(win: &Window, a: &crate::data::addresses::Address) {
    let Some(text) = ics_text(a) else { return };
    let path = store::dir().join("export").join(file_name(a));
    if !crate::data::prefs::write_private(&path, text.as_bytes()) {
        win.toast(t("Couldn't write the file"));
        return;
    }
    let file = gtk::gio::File::for_path(&path);
    let app = gtk::gio::AppInfo::all().into_iter().find(|a| a.id().as_deref() == Some("com.vknxworks.DateCtrl.desktop")).or_else(|| gtk::gio::AppInfo::default_for_type("text/calendar", false));
    crate::ui::lock::expect_return();
    match app {
        Some(app) => {
            let ctx = gtk::prelude::WidgetExt::display(win.widget()).app_launch_context();
            if app.launch(&[file], Some(&ctx)).is_err() {
                win.toast(t("Couldn't open your calendar app"));
            }
        }
        None => win.toast(&f("No calendar app found. Export the .ics file instead ({name}).", &[("name", &file_name(a))])),
    }
}
