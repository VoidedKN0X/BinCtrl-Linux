// SPDX-License-Identifier: GPL-3.0-only
//! BinCtrl for Linux phones: the waste collection calendar for addresses in Belgium (Fost Plus'
//! Recycle! data), with reminders, the sorting guide and recycling parks, on GTK4/libadwaita.

mod api;
mod data;
mod i18n;
mod ics;
mod logos;
mod model;
mod ntfyctrl;
mod remind;
mod rt;
mod store;
mod theme;
mod time;
mod ui;

use adw::prelude::*;
use gtk::gio;

/// BINCTRL_TEST=1: a test instance with its own app id (com.vknxworks.BinCtrl.Test), D-Bus name,
/// notifications, reminder timer and keyring items, so it never talks to your running BinCtrl.
/// Use it with temporary XDG_CONFIG_HOME / XDG_DATA_HOME / XDG_CACHE_HOME.
pub fn is_test() -> bool {
    std::env::var("BINCTRL_TEST").is_ok_and(|v| v == "1")
}

pub fn app_id() -> &'static str {
    if is_test() { "com.vknxworks.BinCtrl.Test" } else { "com.vknxworks.BinCtrl" }
}

fn main() -> gtk::glib::ExitCode {
    let _ = rt::rt();
    gtk::glib::set_application_name("BinCtrl");
    gio::resources_register_include!("binctrl.gresource").expect("bundled resources");
    let app = adw::Application::builder().application_id(app_id()).flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_startup(|app| {
        if let Some(d) = gtk::gdk::Display::default() {
            gtk::IconTheme::for_display(&d).add_resource_path("/com/vknxworks/BinCtrl/icons");
        }
        let p = data::prefs::load();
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
        if let Some(secs) = std::env::var("BINCTRL_QUIT_AFTER").ok().and_then(|s| s.parse::<u32>().ok()) {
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
            remind::check(kind, force, move |n| {
                eprintln!("binctrl: {n} reminder(s) sent");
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
