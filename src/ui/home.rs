// SPDX-License-Identifier: GPL-3.0-only
//! Upcoming, Calendar, Sorting guide and Recycling parks on the floating tab bar; the profile button
//! at the top right opens You. The tabs share a header: the address (tap to switch), when its
//! calendar was updated, refresh.

use std::cell::RefCell;

use adw::prelude::*;

use crate::data::addresses;
use crate::i18n::{f, t};
use crate::store;
use crate::ui::widgets;
use crate::ui::window::Window;

thread_local! {
    /// A launch request (notification, app menu) waiting for the tabs to be shown.
    static PENDING: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The profile button, top right on every tab.
fn avatar(win: &Window) -> gtk::Widget {
    let b = gtk::Button::builder().icon_name("bin-person-symbolic").tooltip_text(t("You")).css_classes(["square-button"]).valign(gtk::Align::Center).build();
    let w = win.clone();
    b.connect_clicked(move |_| crate::ui::you::open(&w));
    b.upcast()
}

/// The top row of a tab: "BinCtrl" wordmark, optional buttons, the profile button.
pub fn top_row(win: &Window, trailing: &[gtk::Widget]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_start(20);
    row.set_margin_end(20);
    row.set_margin_top(12);
    row.set_size_request(-1, 44);
    let mark = gtk::Label::builder().label("BinCtrl").css_classes(["ctrl-wordmark"]).xalign(0.0).hexpand(true).build();
    row.append(&mark);
    for w in trailing {
        row.append(w);
    }
    row.append(&avatar(win));
    row
}

/// Refreshes the address on screen (and says so when it fails and you asked).
pub fn refresh_selected(win: &Window, force: bool) {
    let Some(a) = addresses::selected() else { return };
    let w = win.clone();
    let id = a.id.clone();
    store::refresh(&id, force, move |ok| {
        if !ok && force {
            if let Some(e) = store::state(&a.id).error {
                w.toast(&e);
            }
        }
    });
}

/// The header of the tabs: wordmark, refresh and profile; the address (tap to switch) with when its
/// calendar was updated, or why it couldn't be.
pub fn address_header(win: &Window) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let refresh = widgets::square_button("view-refresh-symbolic", t("Refresh"), {
        let w = win.clone();
        move |_| refresh_selected(&w, true)
    });
    let spinner = adw::Spinner::builder().width_request(20).height_request(20).valign(gtk::Align::Center).visible(false).build();
    b.append(&top_row(win, &[spinner.clone().upcast(), refresh.clone().upcast()]));
    let title_btn = gtk::Button::builder().css_classes(["flat", "place-switch"]).halign(gtk::Align::Start).build();
    let tb = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let title = gtk::Label::builder().xalign(0.0).css_classes(["tab-title-inline"]).ellipsize(gtk::pango::EllipsizeMode::End).build();
    tb.append(&title);
    tb.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
    title_btn.set_child(Some(&tb));
    title_btn.set_margin_start(12);
    title_btn.set_margin_end(20);
    {
        let w = win.clone();
        title_btn.connect_clicked(move |_| pick_address(&w));
    }
    b.append(&title_btn);
    let sub = gtk::Label::builder().xalign(0.0).css_classes(["updated"]).wrap(crate::ui::widgets::large_text()).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).margin_start(20).margin_end(20).margin_bottom(8).build();
    b.append(&sub);
    let update = {
        let (title, sub, spinner, refresh, title_btn) = (title.clone(), sub.clone(), spinner.clone(), refresh.clone(), title_btn.clone());
        move || {
            let Some(a) = addresses::selected() else {
                title_btn.set_visible(false);
                sub.set_visible(false);
                refresh.set_visible(false);
                spinner.set_visible(false);
                return;
            };
            title_btn.set_visible(true);
            sub.set_visible(true);
            refresh.set_visible(true);
            title.set_label(&a.title());
            let s = store::state(&a.id);
            spinner.set_visible(s.loading);
            refresh.set_sensitive(!s.loading);
            let place = if a.nickname.is_some() { a.subtitle() } else { a.city_line() };
            let text = match (&s.error, &s.data) {
                (Some(e), Some(d)) => f("Offline · {when} · {error}", &[("when", &crate::time::ago_inline(d.fetched)), ("error", e)]),
                (Some(e), None) => e.clone(),
                (None, Some(d)) => f("{place} · updated {when}", &[("place", &place), ("when", &crate::time::ago_inline(d.fetched))]),
                (None, None) if s.loading => t("Loading the calendar…").into(),
                _ => place,
            };
            sub.set_label(&text);
            if s.error.is_some() {
                sub.add_css_class("error-text");
            } else {
                sub.remove_css_class("error-text");
            }
        }
    };
    update();
    let u = update.clone();
    addresses::watch(&b, move || u());
    let u = update.clone();
    store::watch(&b, move |_| u());
    // "Updated 5 min ago" moves on.
    widgets::every(&b, 60, update);
    b
}

/// The address switcher: every address, then "Manage addresses".
pub fn pick_address(win: &Window) {
    let ps = addresses::get();
    if ps.list.is_empty() {
        crate::ui::addresses::open_add(win);
        return;
    }
    let mut opts: Vec<(String, String)> = ps.list.iter().map(|p| (p.id.clone(), format!("{} · {}", p.title(), p.city_line()))).collect();
    opts.push(("__manage".into(), t("Manage addresses").into()));
    let w = win.clone();
    widgets::choose(win, t("Addresses"), None, opts, Some(ps.selected.clone()), move |id| {
        if id == "__manage" {
            crate::ui::addresses::open(&w);
        } else {
            addresses::select(&id);
        }
    });
}

/// The floating tab bar: a pill only as wide as its tabs, centred. The selected tab shows its icon
/// and name on a soft block of a deeper accent tone; the others just their icon.
fn tab_bar(stack: &adw::ViewStack, tabs: &[(&'static str, &'static str, &'static str)]) -> gtk::Box {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    bar.add_css_class("ctrl-tabbar");
    // Large text: the room goes to the name of the tab.
    if gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 98304 * 6 / 5) {
        bar.add_css_class("large");
    }
    bar.set_halign(gtk::Align::Center);
    bar.set_valign(gtk::Align::End);
    let mut parts: Vec<(&'static str, gtk::Button, gtk::Image, gtk::Label)> = vec![];
    for (name, title, icon_name) in tabs {
        let img = gtk::Image::from_icon_name(icon_name);
        let label = gtk::Label::builder().label(*title).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["ctrl-tab-label"]).build();
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        inner.set_halign(gtk::Align::Center);
        inner.append(&img);
        inner.append(&label);
        let b = gtk::Button::builder().child(&inner).css_classes(["ctrl-tab"]).tooltip_text(*title).build();
        b.update_property(&[gtk::accessible::Property::Label(title)]);
        let (st, n) = (stack.clone(), *name);
        b.connect_clicked(move |_| {
            if st.visible_child_name().as_deref() != Some(n) {
                widgets::haptic(crate::haptic::TOUCH);
            } else if let Some(page) = st.visible_child() {
                // The tab you are on: back to the top of its list.
                to_top(&page);
            }
            st.set_visible_child_name(n);
        });
        bar.append(&b);
        parts.push((name, b, img, label));
    }
    let update = move |st: &adw::ViewStack| {
        let cur = st.visible_child_name();
        for (name, b, img, label) in &parts {
            let sel = cur.as_deref() == Some(*name);
            if sel {
                b.add_css_class("selected");
            } else {
                b.remove_css_class("selected");
            }
            img.set_pixel_size(if sel { 20 } else { 22 });
            label.set_visible(sel);
            b.set_has_tooltip(!sel);
        }
    };
    update(stack);
    stack.connect_visible_child_name_notify(update);
    bar
}

pub fn page(win: &Window) -> adw::NavigationPage {
    let stack = adw::ViewStack::new();
    // (Each tab as high as it needs to be, not as the highest of them: with the keyboard open there is little height.)
    stack.set_vhomogeneous(false);
    let tabs: [(&str, &str, &str); 4] = [
        ("upcoming", t("Upcoming"), "bin-bin-symbolic"),
        ("calendar", t("Calendar"), "x-office-calendar-symbolic"),
        ("guide", t("Sorting"), "bin-recycle-symbolic"),
        ("parks", t("Parks"), "mark-location-symbolic"),
    ];
    for (name, title, icon) in tabs {
        let content = match name {
            "upcoming" => crate::ui::upcoming::tab(win),
            "calendar" => crate::ui::calendar::tab(win),
            "guide" => crate::ui::guide::tab(win),
            _ => crate::ui::parks::tab(win),
        };
        let tv = adw::ToolbarView::new();
        tv.set_top_bar_style(adw::ToolbarStyle::Flat);
        tv.set_content(Some(&content));
        stack.add_titled_with_icon(&tv, Some(name), title, icon);
    }
    let bar = tab_bar(&stack, &tabs);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&stack));
    // It floats over the page with the page blurred behind it (blurbar.rs, Android's bar blur).
    let bar_blur = crate::ui::blurbar::BlurBar::new(&bar, &stack, 999.0, false);
    bar_blur.set_halign(gtk::Align::Center);
    bar_blur.set_valign(gtk::Align::End);
    overlay.add_overlay(&bar_blur);
    crate::ui::room::bar(win.widget(), &bar_blur);
    // Nothing is focused when a tab opens, so no text field opens the keyboard by itself. (The field of an
    // open question keeps the cursor.)
    {
        let unfocus = |st: &adw::ViewStack| {
            if let Some(root) = st.root().filter(|r| r.downcast_ref::<adw::ApplicationWindow>().is_none_or(|w| w.visible_dialog().is_none())) {
                root.set_focus(None::<&gtk::Widget>);
            }
        };
        stack.connect_visible_child_notify(unfocus);
        // After the window has picked its first focus.
        stack.connect_map(move |st| {
            let st = st.clone();
            gtk::glib::idle_add_local_once(move || unfocus(&st));
        });
    }
    // BINCTRL_TEST_FRAMES=12: after 12 s, scrolls the visible list for 4 s and prints the frame times.
    #[cfg(feature = "testhooks")]
    if crate::is_test() {
        crate::ui::frametest::schedule(&stack, "BINCTRL_TEST_FRAMES");
    }
    win.set_tabs(Some(stack.clone()));
    let tv = adw::ToolbarView::new();
    let h = adw::HeaderBar::builder().show_title(false).build();
    h.set_visible(false);
    tv.add_top_bar(&h);
    tv.set_content(Some(&overlay));
    // Tablets and foldables: the tabs move to a header, the floating bar goes.
    let wide = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MinWidth, 700.0, adw::LengthUnit::Sp));
    wide.add_setter(&bar_blur, "visible", Some(&false.to_value()));
    wide.add_setter(&h, "visible", Some(&true.to_value()));
    let top = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
    h.set_title_widget(Some(&top));
    h.set_show_title(true);
    win.widget().add_breakpoint(wide);
    // Showing an address that hasn't been refreshed in a while: refresh it.
    {
        let w = win.clone();
        addresses::watch(&tv, move || refresh_selected(&w, false));
        let w = win.clone();
        widgets::every(&tv, 600, move || refresh_selected(&w, false));
    }
    adw::NavigationPage::builder().title("BinCtrl").tag("home").child(&tv).build()
}

/// Something to open once the tabs are shown (after the lock screen).
pub fn request_launch(target: &str) {
    PENDING.with(|p| p.replace(Some(target.to_string())));
    if let Some(w) = Window::current() {
        run_pending(&w);
    }
}

pub fn run_pending(win: &Window) {
    if !win.is_home() || crate::data::lock::enabled_and_locked() {
        return;
    }
    if let Some(target) = PENDING.with(|p| p.borrow_mut().take()) {
        let w = win.clone();
        gtk::glib::idle_add_local_once(move || crate::ui::open_target(&w, &target));
    }
}

/// Runs what was waiting for the tabs: a launch request, the first refresh, and the test hooks.
pub fn after_start(win: &Window) {
    run_pending(win);
    refresh_selected(win, false);
    // No address yet: straight to adding one.
    if addresses::get().list.is_empty() && hook!("BINCTRL_PAGE").is_err() {
        let w = win.clone();
        gtk::glib::idle_add_local_once(move || crate::ui::addresses::open_add(&w));
    }
    // For checking screens on a device: BINCTRL_TAB=calendar, BINCTRL_PAGE=you|settings|…
    if let Ok(t) = hook!("BINCTRL_TAB") {
        win.select_tab(&t);
    }
    // Several, a few seconds apart: BINCTRL_PAGE=settings,you.
    if let Ok(p) = hook!("BINCTRL_PAGE") {
        for (i, target) in p.split(',').map(str::to_string).enumerate() {
            let w = win.clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(300 + 6000 * i as u64), move || crate::ui::open_target(&w, &target));
        }
    }
    // BINCTRL_TEST_SOAK=<secs> (test builds): every few seconds the next tab or screen, for long runs.
    #[cfg(feature = "testhooks")]
    {
        let mut steps: Vec<crate::ui::soak::Step> = vec![];
        for t in ["upcoming", "calendar", "guide", "parks", "addresses", "add-address", "fraction/2", "search/glas", "park/1", "points", "you", "settings", "settings-end", "refresh", "upcoming"] {
            let w = win.clone();
            steps.push((t, std::rc::Rc::new(move || crate::ui::open_target(&w, t))));
        }
        crate::ui::soak::start(win.widget(), "BINCTRL_TEST_SOAK", "BINCTRL_TEST_FONT", steps);
    }
}

/// Scrolls the tab's main list back to its top (a tap on the tab that is already open): the first
/// scrolled list on screen under `page` that isn't at its top. Animated over a quarter of a second;
/// at once when animations are off or the way is long. At the top already: nothing happens.
///
/// A tab with no scrolled list under it at all says so in the log: either it is one fixed page, or the
/// handler was given a stack that doesn't hold the tabs' pages and does nothing (MapsCtrl 1.0.11).
fn to_top(page: &gtk::Widget) {
    use adw::prelude::*;
    let mut lists = 0;
    let mut queue = std::collections::VecDeque::from([page.clone()]);
    while let Some(w) = queue.pop_front() {
        if !w.is_mapped() {
            continue;
        }
        if let Some(sc) = w.downcast_ref::<gtk::ScrolledWindow>() {
            lists += 1;
            let adj = sc.vadjustment();
            let from = adj.value();
            if from > adj.lower() {
                let animate = gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_animations()) && from - adj.lower() < 20.0 * adj.page_size().max(1.0);
                if animate {
                    let (a2, to) = (adj.clone(), adj.lower());
                    let target = adw::CallbackAnimationTarget::new(move |v| a2.set_value(v));
                    adw::TimedAnimation::builder().widget(sc).value_from(from).value_to(to).duration(250).easing(adw::Easing::EaseOutCubic).target(&target).build().play();
                } else {
                    adj.set_value(adj.lower());
                }
                return;
            }
        }
        let mut c = w.first_child();
        while let Some(x) = c {
            c = x.next_sibling();
            queue.push_back(x);
        }
    }
    if lists == 0 {
        gtk::glib::g_warning!("tab-to-top", "no scrolled list under the open tab: nothing to scroll");
    }
}
