// SPDX-License-Identifier: GPL-3.0-only
//! Recycling parks: the ones for your address with whether they're open now, their week, changed
//! days (holidays) and what to know before you go, each opening in your maps app (MapsCtrl through a
//! geo: link). Then other collection points: glass bins, Bebat battery points and thrift stores.

use std::rc::Rc;

use adw::prelude::*;

use crate::data::addresses;
use crate::i18n::{f, t};
use crate::model::Point;
use crate::store;
use crate::time::{self, Date};
use crate::ui::widgets;
use crate::ui::window::Window;
use crate::{api, rt};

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
    let f2 = fill.clone();
    addresses::watch(&body, move || f2());
    let f2 = fill.clone();
    store::watch(&body, move |id| {
        if addresses::selected().is_some_and(|a| a.id == id) {
            f2()
        }
    });
    // "Open now" moves on.
    widgets::every(&body, 120, fill);
    outer.upcast()
}

fn hm(s: &str) -> i32 {
    time::parse_hm(s).map(|(h, m)| h * 60 + m).unwrap_or(0)
}

/// The hours of a day at the end of its row, or under the day in large text (side by side they broke the day's name).
fn hours_in(r: &adw::ActionRow, v: &gtk::Label) {
    if !widgets::large_text() {
        return r.add_suffix(v);
    }
    let s = r.subtitle().unwrap_or_default();
    r.set_subtitle(&if s.is_empty() { gtk::glib::markup_escape_text(&v.text()).to_string() } else { format!("{}\n{s}", gtk::glib::markup_escape_text(&v.text())) });
}

/// "09:30–17:10, 13:00–16:00".
pub fn hours_text(h: &[(String, String)]) -> String {
    h.iter().map(|(a, b)| format!("{}–{}", time::hm_label(a), time::hm_label(b))).collect::<Vec<_>>().join(", ")
}

/// A day's name in the middle of a line. In English and German the days of the week keep their capital ("tomorrow", "Tuesday").
fn in_a_line(day: String, ahead: i64) -> String {
    in_a_line_of(crate::i18n::language(), day, ahead)
}

fn in_a_line_of(language: &str, day: String, ahead: i64) -> String {
    if ahead > 1 && matches!(language, "de" | "en") { day } else { day.to_lowercase() }
}

/// Open now (until when), or when it opens next. (text, open now)
pub fn status(p: &Point) -> (String, bool) {
    if !p.has_hours() {
        return (String::new(), false);
    }
    let today = time::today();
    let now = time::minutes_now();
    for (from, until) in p.hours_on(today) {
        if now >= hm(&from) && now < hm(&until) {
            return (f("Open now · until {time}", &[("time", &time::hm_label(&until))]), true);
        }
    }
    for i in 0..14 {
        let day = today.add(i);
        for (from, _) in p.hours_on(day) {
            if i > 0 || hm(&from) > now {
                let when = if i == 0 { time::hm_label(&from) } else { format!("{} {}", in_a_line(time::relative_day(day, today), i), time::hm_label(&from)) };
                return (f("Closed · opens {when}", &[("when", &when)]), false);
            }
        }
    }
    (t("Closed").into(), false)
}

fn render(win: &Window, body: &gtk::Box) {
    let Some((_, d)) = crate::ui::upcoming::empty_state(win, body) else { return };
    let g = widgets::Group::new(Some(t("Recycling parks")));
    if d.parks.is_empty() {
        g.add(&widgets::row(t("No recycling parks known"), Some(t("Recycle! lists none for this postcode. Your waste company's site has them.")), Some("dialog-information-symbolic")));
    }
    for (i, p) in d.parks.iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        row.add_css_class("collection-row");
        let (st, open) = status(p);
        let tile = gtk::Image::builder().icon_name("mark-location-symbolic").pixel_size(20).css_classes(["row-tile"]).valign(gtk::Align::Center).build();
        tile.set_size_request(40, 40);
        if open {
            tile.add_css_class("open-tile");
        }
        row.append(&tile);
        let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
        names.set_hexpand(true);
        names.set_valign(gtk::Align::Center);
        names.append(&gtk::Label::builder().label(p.name.get()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["fraction-name"]).build());
        names.append(&gtk::Label::builder().label(p.address()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["tile-sub"]).build());
        if !st.is_empty() {
            names.append(&gtk::Label::builder().label(&st).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(if open { ["tile-sub", "ok-text"] } else { ["tile-sub", "muted"] }).build());
        }
        row.append(&names);
        row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        let w = win.clone();
        g.add(&widgets::row_button(&row, move || open_park_at(&w, i)));
    }
    body.append(&g.root);

    let g = widgets::Group::new(Some(t("Other collection points")));
    let w = win.clone();
    g.add(&widgets::nav_row(t("Glass bins, Bebat points and thrift stores"), Some(t("Around your recycling parks")), Some("find-location-symbolic"), move || open_points(&w)));
    body.append(&g.root);
}

/// Opens a place in the maps app (geo: link, MapsCtrl handles it).
pub fn open_map(win: &Window, p: &Point) {
    if p.lat == 0.0 && p.lon == 0.0 {
        win.toast(t("Recycle! has no location for this one"));
        return;
    }
    let label: String = p.name.get().chars().filter(|c| !"()&?#".contains(*c)).collect();
    let uri = format!("geo:{:.6},{:.6}?q={:.6},{:.6}({})", p.lat, p.lon, p.lat, p.lon, api::enc(&label));
    crate::ui::lock::expect_return();
    let w = win.clone();
    gtk::UriLauncher::new(&uri).launch(Some(win.widget()), gtk::gio::Cancellable::NONE, move |r| {
        if r.is_err() {
            w.toast(t("No maps app found"));
        }
    });
}

pub fn open_park_at(win: &Window, i: usize) {
    let Some(a) = addresses::selected() else { return };
    let Some(d) = store::data(&a.id) else { return };
    if let Some(p) = d.parks.get(i) {
        open_point(win, p);
    }
}

/// A park (or another point): where, open now, the week, changed days, what to know, map.
pub fn open_point(win: &Window, p: &Point) {
    let body = widgets::column();
    let head = gtk::Box::new(gtk::Orientation::Vertical, 4);
    head.set_margin_start(20);
    head.set_margin_end(20);
    head.set_margin_top(10);
    head.append(&gtk::Label::builder().label(p.name.get()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["title-2"]).build());
    let kind = p.kind_name.get();
    let addr = p.address();
    head.append(&gtk::Label::builder().label(if kind.is_empty() { addr } else { format!("{kind} · {addr}") }).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["dim-label"]).build());
    let (st, open) = status(p);
    if !st.is_empty() {
        head.append(&gtk::Label::builder().label(&st).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(if open { ["ok-text"] } else { ["muted"] }).build());
    }
    body.append(&head);
    let (w, p2) = (win.clone(), p.clone());
    let map = widgets::cta(t("Open in maps"), Some("mark-location-symbolic"), move |_| open_map(&w, &p2));
    map.set_margin_start(20);
    map.set_margin_end(20);
    map.set_margin_top(14);
    body.append(&map);

    if p.has_hours() {
        let today = time::today();
        let monday = today.add(-(today.weekday() as i64 - 1));
        let g = widgets::Group::new(Some(t("Opening hours this week")));
        for i in 0..7 {
            let day = monday.add(i);
            let h = p.hours_on(day);
            let r = widgets::row(&time::weekday_long(day.weekday()), None, None);
            let v = gtk::Label::builder().label(if h.is_empty() { t("Closed").to_string() } else { hours_text(&h) }).css_classes(["numeric"]).build();
            if h.is_empty() {
                v.add_css_class("muted");
            }
            if day == today {
                r.add_css_class("today-row");
            }
            let regular = p.period(day).and_then(|per| per.days.iter().find(|x| x.day == (day.weekday() % 7) as u8)).map(|x| x.hours.clone()).unwrap_or_default();
            if regular != h {
                r.set_subtitle(&gtk::glib::markup_escape_text(&f("{date}: other hours", &[("date", &time::date_label(day))])));
                v.add_css_class("changed-text");
            }
            hours_in(&r, &v);
            g.add(&r);
        }
        body.append(&g.root);
        // Days with other hours coming up (holidays).
        let mut ex: Vec<_> = p.exceptions.iter().filter_map(|e| Some((Date::parse(&e.date)?, e))).filter(|(d, _)| *d >= today && d.days() - today.days() <= 90).collect();
        ex.sort_by_key(|(d, _)| *d);
        if !ex.is_empty() {
            let g = widgets::Group::new(Some(t("Other hours coming up")));
            for (d, e) in ex {
                let r = widgets::row(&time::date_long(d), None, Some("dialog-warning-symbolic"));
                let v = gtk::Label::builder().label(if e.open && !e.hours.is_empty() { hours_text(&e.hours) } else { t("Closed").to_string() }).css_classes(["numeric", "changed-text"]).build();
                hours_in(&r, &v);
                g.add(&r);
            }
            body.append(&g.root);
        }
    }

    let info = [p.access.get(), p.info.get()].into_iter().map(|s| crate::ui::guide::plain(&s)).filter(|s| s.chars().count() > 1).collect::<Vec<_>>();
    let mut seen = vec![];
    let info: Vec<String> = info.into_iter().filter(|s| if seen.contains(s) { false } else { seen.push(s.clone()); true }).collect();
    if !info.is_empty() {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        for s in info {
            card.append(&widgets::text(&s, &["rule-text"]));
        }
        let g = widgets::Group::new(Some(t("Good to know")));
        let c = widgets::card(&card, true);
        c.set_margin_start(20);
        c.set_margin_end(20);
        g.root.remove(&g.list);
        g.root.insert_child_after(&c, g.root.first_child().as_ref());
        body.append(&g.root);
    }
    let link = p.more_link.get();
    if link.starts_with("http") {
        let title = p.more_title.get();
        let w = win.clone();
        let b = widgets::secondary(if title.is_empty() { t("More info") } else { &title }, Some("web-browser-symbolic"), move |_| widgets::open_url(&w, &link));
        b.set_margin_start(20);
        b.set_margin_end(20);
        b.set_margin_top(16);
        body.append(&b);
    }
    let (page, _) = widgets::page(&p.name.get(), &widgets::scroll(&body));
    win.push(&page);
}

/// Other collection points of one type in the area of your recycling parks, those in your postcode
/// first.
pub fn open_points(win: &Window) {
    let Some(a) = addresses::selected() else { return };
    let Some(d) = store::data(&a.id) else { return };
    let body = widgets::column();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let parks: Vec<&Point> = d.parks.iter().filter(|p| p.lat != 0.0).collect();
    let (w, a2) = (win.clone(), a.clone());
    let area = if parks.is_empty() {
        None
    } else {
        let (mut s, mut wst, mut n, mut e) = (90.0f64, 180.0f64, -90.0f64, -180.0f64);
        for p in &parks {
            s = s.min(p.lat);
            n = n.max(p.lat);
            wst = wst.min(p.lon);
            e = e.max(p.lon);
        }
        Some(((s - 0.02, wst - 0.03), (n + 0.02, e + 0.03)))
    };
    let load: Rc<dyn Fn(&'static str)> = {
        let list = list.clone();
        Rc::new(move |type_id: &'static str| {
            widgets::clear(&list);
            let Some((sw, ne)) = area else {
                list.append(&widgets::empty("dialog-information-symbolic", t("No area to look in"), Some(t("Recycle! knows no recycling parks for this postcode, so BinCtrl doesn't know where to look."))));
                return;
            };
            list.append(&widgets::loading());
            let (list, w, zip) = (list.clone(), w.clone(), a2.zipcode.clone());
            rt::spawn_local(async move {
                let r = rt::run(async move { api::points(type_id, sw, ne).await }).await;
                widgets::clear(&list);
                match r {
                    Err(e) => list.append(&widgets::empty("dialog-warning-symbolic", t("Couldn't load them"), Some(&api::humanize(&e)))),
                    Ok(v) if v.is_empty() => list.append(&widgets::empty("find-location-symbolic", t("None around here"), None)),
                    Ok(mut v) => {
                        v.sort_by_key(|p| (p.zipcode != zip, p.zipcode.clone(), p.name.get().to_lowercase()));
                        let g = widgets::Group::new(None).with_footer(&f("{n} found. Tap one to open it in your maps app.", &[("n", &v.len())]));
                        for p in v.into_iter().take(150) {
                            let sub = p.address();
                            let w2 = w.clone();
                            let p2 = p.clone();
                            let r = widgets::nav_row(&p.name.get(), Some(&sub), None, move || {
                                if p2.has_hours() || !p2.info.is_empty() {
                                    open_point(&w2, &p2);
                                } else {
                                    open_map(&w2, &p2);
                                }
                            });
                            g.add(&r);
                        }
                        list.append(&g.root);
                    }
                }
            });
        })
    };
    let items: Vec<(&'static str, String)> = vec![(api::POINT_TYPES[0].1, t("Glass bins").into()), (api::POINT_TYPES[1].1, t("Bebat (batteries)").into()), (api::POINT_TYPES[2].1, t("Thrift stores").into())];
    let l2 = load.clone();
    body.append(&widgets::chips(items, Some(api::POINT_TYPES[0].1), move |v| l2(v)));
    body.append(&list);
    load(api::POINT_TYPES[0].1);
    let (page, _) = widgets::page(t("Collection points"), &widgets::scroll(&body));
    win.push(&page);
}

#[cfg(test)]
mod tests {
    #[test]
    fn days_in_the_middle_of_a_line() {
        for (language, tomorrow, day, line) in [("en", "Tomorrow", "Tuesday", "Tuesday"), ("de", "Morgen", "Dienstag", "Dienstag"), ("nl", "Morgen", "Dinsdag", "dinsdag"), ("fr", "Demain", "Mardi", "mardi")] {
            assert_eq!(super::in_a_line_of(language, tomorrow.into(), 1), tomorrow.to_lowercase());
            assert_eq!(super::in_a_line_of(language, day.into(), 3), line);
        }
    }
}
