// SPDX-License-Identifier: GPL-3.0-only
//! The one window: the tabs with pushed screens on top, toasts, and the app lock watching when you
//! leave and come back.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::t;
use crate::data::lock;

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    win: adw::ApplicationWindow,
    nav: adw::NavigationView,
    toasts: adw::ToastOverlay,
    tabs: RefCell<Option<adw::ViewStack>>,
    /// What's at the bottom of the navigation stack: "home" or "locked".
    root: RefCell<String>,
}

thread_local! {
    static CURRENT: RefCell<Option<Window>> = const { RefCell::new(None) };
}

impl Window {
    pub fn new(app: &adw::Application) -> Self {
        let nav = adw::NavigationView::new();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&nav));
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("BinCtrl")
            .default_width(400)
            .default_height(800)
            .width_request(360)
            .height_request(120)
            .build();
        crate::ui::cover::install(&win, &toasts);
        crate::ui::calm::dialogs(&win);
        crate::ui::inview::pages(&win);
        win.connect_close_request(|_| {
            crate::ui::lock::on_background();
            gtk::glib::Propagation::Proceed
        });
        win.connect_is_active_notify(|w| {
            if w.is_active() {
                crate::ui::lock::on_foreground();
            } else {
                crate::ui::lock::on_background();
            }
        });
        // Closed screens are freed (release.rs).
        crate::ui::release::watch(&win, &nav);
        let this = Self(Rc::new(Inner { win, nav, toasts, tabs: RefCell::new(None), root: RefCell::new(String::new()) }));
        CURRENT.with(|c| c.replace(Some(this.clone())));
        this
    }

    pub fn current() -> Option<Window> {
        CURRENT.with(|c| c.borrow().clone())
    }
    pub fn present(&self) {
        self.0.win.present();
    }
    pub fn widget(&self) -> &adw::ApplicationWindow {
        &self.0.win
    }
    pub fn push(&self, p: &adw::NavigationPage) {
        self.0.nav.push(p);
    }
    pub fn nav(&self) -> &adw::NavigationView {
        &self.0.nav
    }
    pub fn pop(&self) {
        self.0.nav.pop();
    }
    /// Closes every pushed screen.
    pub fn pop_to_root(&self) {
        let stack = self.0.nav.navigation_stack();
        if let Some(first) = stack.item(0).and_downcast::<adw::NavigationPage>() {
            self.0.nav.pop_to_page(&first);
        }
    }
    /// Messages sit above the floating tab bar while the tabs show, not on it.
    fn lift_toasts(&self) {
        if self.0.nav.visible_page().and_then(|p| p.tag()).is_some_and(|t| t == "home") {
            self.0.toasts.add_css_class("above-bar");
        } else {
            self.0.toasts.remove_css_class("above-bar");
        }
    }
    pub fn toast(&self, t: &str) {
        // A long text wraps instead of being cut off at the edge of the message.
        let toast = adw::Toast::new("");
        // Fewer characters a line when the text is large, or the message is measured wider than the screen,
        // too low for its lines, and the first and last line are cut off.
        let chars = (30.0 * 98304.0 / gtk::Settings::default().map_or(98304, |s| s.gtk_xft_dpi()).max(98304) as f64) as i32;
        // (But as many as its longest word has, up to 19: a word stays whole where there is room.)
        let chars = t.split_whitespace().map(|w| w.chars().count() as i32).max().unwrap_or(0).min(19).max(chars);
        let label = gtk::Label::builder().label(t).wrap(t.chars().count() as i32 > chars).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(chars).justify(gtk::Justification::Center).build();
        toast.set_custom_title(Some(&label));
        toast.set_timeout(4);
        self.lift_toasts();
        self.0.toasts.add_toast(toast);
    }
    pub fn set_tabs(&self, s: Option<adw::ViewStack>) {
        self.0.tabs.replace(s);
    }
    pub fn is_home(&self) -> bool {
        *self.0.root.borrow() == "home"
    }
    /// Shows a main tab ("upcoming", "calendar", "guide", "parks"), closing pushed screens.
    pub fn select_tab(&self, name: &str) {
        if !self.is_home() {
            return;
        }
        self.pop_to_root();
        if let Some(s) = self.0.tabs.borrow().as_ref() {
            s.set_visible_child_name(name);
        }
    }

    /// The right screen at the bottom of the stack: the tabs, or nothing behind the lock screen.
    pub fn show_root(&self) {
        let locked = lock::enabled() && !lock::is_open();
        let want = if locked && *self.0.root.borrow() != "home" { "locked" } else { "home" };
        if *self.0.root.borrow() == want {
            return;
        }
        self.0.root.replace(want.into());
        self.0.tabs.replace(None);
        let page = match want {
            // Nothing is built or loaded behind the lock screen until it's unlocked.
            "locked" => adw::NavigationPage::builder().title("BinCtrl").tag("locked").child(&gtk::Box::new(gtk::Orientation::Vertical, 0)).build(),
            _ => crate::ui::home::page(self),
        };
        // The screens it replaces are freed (release.rs), like closed ones.
        let old: Vec<gtk::Widget> = self.0.nav.navigation_stack().iter::<gtk::Widget>().flatten().collect();
        self.0.nav.replace(&[page]);
        for p in old {
            crate::ui::release::removed(&p);
        }
        if want == "home" {
            crate::ui::home::after_start(self);
        }
    }

    /// Builds the first screen (and the lock screen over it when the app lock is on).
    pub fn start(&self) {
        // For tests on a device: BINCTRL_IMPORT=export.json applies a backup (as Restore does, without asking).
        if let Some(text) = hook!("BINCTRL_IMPORT").ok().and_then(|f| std::fs::read_to_string(f).ok()) {
            if let Ok(e) = crate::data::backup::parse(&text) {
                crate::data::addresses::update(|d| crate::data::backup::apply_addresses(d, &e));
                let p = crate::data::prefs::update(|p| crate::data::backup::apply_settings(p, &e.settings));
                crate::theme::apply(&p.theme);
                crate::theme::set_options(p.wallpaper_colour, p.reduce_transparency);
                crate::remind::apply();
            }
        }
        self.show_root();
        if lock::enabled() && !lock::is_open() {
            crate::ui::lock::lock_screen(self);
        }
        tell_unreadable(self.widget());
        let me = self.clone();
        crate::saved::on_failure(move || {
            let now = me.widget().is_visible() && !(crate::data::lock::enabled() && !crate::data::lock::is_open());
            if now {
                me.toast(crate::i18n::t("This couldn't be saved. Is this phone's storage full?"));
            }
            now
        });
        crate::saved::later();
    }
}

/// Says once what of the app's own files couldn't be read.
/// Not behind the app lock: the note stays until it is unlocked (lock.rs asks again then).
pub fn tell_unreadable(win: &adw::ApplicationWindow) {
    if crate::ui::cover::shown(win) {
        return;
    }
    let dir = crate::data::prefs::dir();
    crate::ui::unreadable::tell(win, &[
        (dir.join("settings.json"), t("Settings: some are back to what they were at the start, so reminders may be off. Check them.")),
        (dir.join("addresses.json"), t("Addresses: some may be missing. Add them again.")),
        (crate::data::lock::lost_file(), t("App lock: what it saved was damaged, so the lock is off now. Set a PIN again.")),
    ]);
}
