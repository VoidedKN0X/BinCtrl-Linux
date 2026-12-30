// SPDX-License-Identifier: GPL-3.0-only
// The shared Ctrl file: not every app uses all of it (set_radius, set_backdrop).
#[allow(dead_code)]
pub mod blurbar;
pub mod fit;
#[cfg(feature = "testhooks")]
pub mod frametest;
pub mod addresses;
pub mod calendar;
pub mod guide;
pub mod home;
#[allow(dead_code)] // shared file, not every app uses all of it
pub mod cover;
pub mod calm;
pub mod inview;
pub mod room;
mod title_slot;
pub mod lock;
pub mod unreadable;
pub mod parks;
pub mod release;
pub mod settings;
#[cfg(feature = "testhooks")]
pub mod soak;
pub mod upcoming;
pub mod hint;
pub mod widgets;
pub mod window;
pub mod you;

use window::Window;

/// Opens what a launch request, a notification or BINCTRL_PAGE points at: a tab name ("upcoming",
/// "calendar", "guide", "parks"), "day/<date>[/<address>]" (the calendar on that day), "address/<id>",
/// "addresses", "add-address", "fraction/<n>" (the guide's n-th fraction), "search/<text>",
/// "park/<n>", "points", "you", "settings", "settings-end", "app-lock", "refresh".
pub fn open_target(win: &Window, target: &str) {
    let parts: Vec<&str> = target.splitn(3, '/').collect();
    let p = |i: usize| parts.get(i).copied().unwrap_or("");
    match p(0) {
        "upcoming" | "calendar" | "guide" | "parks" => win.select_tab(p(0)),
        "day" => {
            if crate::data::addresses::find(p(2)).is_some() {
                crate::data::addresses::select(p(2));
            }
            win.select_tab("calendar");
            if let Some(d) = crate::time::Date::parse(p(1)) {
                calendar::show_day(d);
            }
        }
        "address" => {
            if crate::data::addresses::find(p(1)).is_some() {
                crate::data::addresses::select(p(1));
            }
            win.select_tab("upcoming");
        }
        "addresses" => addresses::open(win),
        "add-address" => addresses::open_add(win),
        "fraction" => {
            win.select_tab("guide");
            guide::open_fraction_at(win, p(1).parse().unwrap_or(0));
        }
        "search" => {
            win.select_tab("guide");
            guide::search(p(1));
        }
        "park" => {
            win.select_tab("parks");
            parks::open_park_at(win, p(1).parse().unwrap_or(0));
        }
        "points" => parks::open_points(win),
        "refresh" => home::refresh_selected(win, true),
        "you" => you::open(win),
        "toast" => win.toast("A message that is long enough to wrap over two lines"),
        "settings" => settings::open(win, false),
        "settings-end" => settings::open(win, true),
        "app-lock" => lock::pin_request(win, lock::Request::Enable, || {}),
        _ => {}
    }
}
