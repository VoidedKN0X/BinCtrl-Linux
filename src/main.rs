// SPDX-License-Identifier: GPL-3.0-only
//! BinCtrl for Linux phones: the waste collection calendar for addresses in Belgium (Fost Plus'
//! Recycle! data), with reminders, the sorting guide and recycling parks, on GTK4/libadwaita.


/// Test and measuring hooks (environment variables) exist only in builds with the `testhooks`
/// feature; in a normal build they read as unset and their names aren't in the program.
#[cfg(feature = "testhooks")]
macro_rules! hook {
    ($n:expr) => {
        std::env::var($n)
    };
}
#[cfg(not(feature = "testhooks"))]
macro_rules! hook {
    ($n:expr) => {{
        let _ = &$n;
        Err::<String, std::env::VarError>(std::env::VarError::NotPresent)
    }};
}
#[cfg(feature = "testhooks")]
#[allow(unused_macros)]
macro_rules! hook_os {
    ($n:expr) => {
        std::env::var_os($n)
    };
}
#[cfg(not(feature = "testhooks"))]
#[allow(unused_macros)]
macro_rules! hook_os {
    ($n:expr) => {{
        let _ = &$n;
        None::<std::ffi::OsString>
    }};
}

mod api;
mod data;
mod doubles;
mod haptic;
mod i18n;
// (Shared: each app uses the part it needs.)
#[allow(dead_code)]
mod intact;
mod ics;
mod picsize;
mod plain_svg;
mod logos;
mod model;
mod places;
mod ntfyctrl;
mod remind;
mod rt;
mod saved;
mod store;
mod theme;
mod time;
mod ui;
#[cfg(all(test, feature = "testhooks"))]
mod fuzz_tests;
#[cfg(all(test, feature = "testhooks"))]
mod fuzzmock;


use adw::prelude::*;
use gtk::gio;

/// BINCTRL_TEST=1: a test instance with its own app id (com.vknxworks.BinCtrl.Test), D-Bus name,
/// notifications, reminder timer and keyring items, so it never talks to your running BinCtrl.
/// Use it with temporary XDG_CONFIG_HOME / XDG_DATA_HOME / XDG_CACHE_HOME.
/// This program's path for timers and registrations. While a new version is being installed over a
/// running one, Linux reports the old file as "… (deleted)": then the installed copy
/// (~/.local/bin/binctrl) is the one to start.
pub fn stable_exe() -> String {
    let own = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let own = own.trim_end_matches(" (deleted)").to_string();
    if !own.is_empty() && std::path::Path::new(&own).is_file() {
        return own;
    }
    let installed = gtk::glib::home_dir().join(".local/bin/binctrl");
    if installed.is_file() { installed.display().to_string() } else { "binctrl".into() }
}

pub fn is_test() -> bool {
    if !cfg!(feature = "testhooks") {
        return false;
    }
    hook!("BINCTRL_TEST").is_ok_and(|v| v == "1")
}

pub fn app_id() -> &'static str {
    if is_test() { "com.vknxworks.BinCtrl.Test" } else { "com.vknxworks.BinCtrl" }
}

fn main() -> gtk::glib::ExitCode {
    // The main thread owns the main context from here on: a thread that is ready before run() starts would take it otherwise, and the app wouldn't open.
    let context = gtk::glib::MainContext::default();
    let _main = context.acquire();
    data::guard::harden_process();
    // How the lock's file is, before anything is written.
    data::lock::init();
    let _ = rt::rt();
    // "Forgot PIN?": what it started is finished before anything shows.
    data::reset::finish();
    // The app lock's state in the keyring and in the app's files are brought in line, off the start
    // path (it asks the keyring). A lock that was taken off by deleting a file comes back on.
    std::thread::spawn(|| {
        let turned_on = data::lock::reconcile();
        gtk::glib::MainContext::default().invoke(move || ui::lock::settled(turned_on));
    });
    gtk::glib::set_application_name("BinCtrl");
    gio::resources_register_include!("binctrl.gresource").expect("bundled resources");
    let app = adw::Application::builder().application_id(app_id()).flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_startup(|app| {
        // The phone locks its screen or goes to sleep: BinCtrl locks with it.
        data::guard::on_screen_lock(|| {
            if data::lock::enabled() && data::lock::is_open() {
                ui::lock::lock_now();
            }
        });
        if let Some(d) = gtk::gdk::Display::default() {
            gtk::IconTheme::for_display(&d).add_resource_path("/com/vknxworks/BinCtrl/icons");
        }
        let p = data::prefs::load();
        // Test hook: BINCTRL_TEST_FONT / CTRL_FONT_SCALE=1.25 scales every text like the phone's text size setting.
        #[cfg(feature = "testhooks")]
        ui::soak::font("BINCTRL_TEST_FONT");
        theme::init("/com/vknxworks/BinCtrl", &p.theme, p.wallpaper_colour, p.reduce_transparency);
        remind::init(app);
        let quit = gio::SimpleAction::new("quit", None);
        let a = app.clone();
        quit.connect_activate(move |_, _| a.quit());
        app.add_action(&quit);
        // A tapped reminder: "day/<date>/<address>"; also "settings", a tab name ("" opens the app as it was).
        let open = gio::SimpleAction::new("open", Some(gtk::glib::VariantTy::STRING));
        let a = app.clone();
        open.connect_activate(move |_, v| {
            activate(&a, true);
            if let Some(target) = v.and_then(|v| v.str().map(str::to_owned)).filter(|s| !s.is_empty()) {
                ui::home::request_launch(&target);
            }
        });
        app.add_action(&open);
        // NtfyCtrl wakes BinCtrl (without a window) for the evening and morning reminders.
        ntfyctrl::install_action(app, remind::on_wake);
        if !ntfyctrl::service_mode() {
            remind::apply();
        }
        // For tests: BINCTRL_QUIT_AFTER=40 quits after 40 seconds, taking back every notification it
        // sent (so a test leaves nothing behind on the phone).
        if let Some(secs) = hook!("BINCTRL_QUIT_AFTER").ok().and_then(|s| s.parse::<u32>().ok()) {
            let a = app.clone();
            gtk::glib::timeout_add_seconds_local_once(secs, move || {
                remind::withdraw_all();
                a.quit();
            });
        }
    });
    app.connect_command_line(|app, cl| {
        let args: Vec<String> = cl.arguments().iter().map(|a| a.to_string_lossy().to_string()).collect();
        // `binctrl --remind [evening|morning] [--force]`: the reminder check (from the systemd timer).
        if let Some(i) = args.iter().position(|a| a == "--remind") {
            let kind = args.get(i + 1).and_then(|k| remind::Kind::parse(k));
            let force = args.iter().any(|a| a == "--force");
            let hold = app.hold();
            let a = app.clone();
            remind::check(kind, force, move |_| {
                // A moment for the notification to reach the desktop before a window-less process ends.
                gtk::glib::timeout_add_seconds_local_once(3, move || {
                    drop(hold);
                    if ui::window::Window::current().is_none() {
                        a.quit();
                    }
                });
            });
            return 0.into();
        }
        let target = args.iter().find_map(|a| match a.as_str() {
            "--calendar" => Some("calendar".to_string()),
            "--guide" => Some("guide".to_string()),
            "--parks" => Some("parks".to_string()),
            "--add-address" => Some("add-address".to_string()),
            _ => None,
        });
        if let Some(g) = &target {
            ui::home::request_launch(g);
        }
        activate(app, true);
        0.into()
    });
    app.connect_activate(|app| activate(app, true));
    app.connect_shutdown(|_| {
        if is_test() {
            remind::withdraw_all();
        }
    });
    app.run()
}

fn activate(app: &adw::Application, show: bool) {
    if let Some(w) = ui::window::Window::current() {
        if show {
            w.present();
        }
        return;
    }
    if !show {
        return;
    }
    let win = ui::window::Window::new(app);
    win.start();
    win.present();
}
