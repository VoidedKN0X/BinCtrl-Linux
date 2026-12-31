// SPDX-License-Identifier: GPL-3.0-only
//! Settings: reminders (times, addresses, fractions), what's shown, the calendar app, backup and
//! restore, storage, appearance, and privacy and security (the app lock).

use adw::prelude::*;

use crate::data::{addresses, backup, lock, prefs};
use crate::i18n::{f, t};
use crate::ui::lock::Request;
use crate::ui::widgets::{self, Group};
use crate::ui::window::Window;

pub fn open(win: &Window, to_end: bool) {
    let body = widgets::column();
    let sc = widgets::scroll(&body);
    let (page, _) = widgets::page(t("Settings"), &sc);
    fill(win, &body);
    let (w, b) = (win.clone(), body.clone());
    // Coming back from the PIN screens: show the current state.
    page.connect_showing(move |_| fill(&w, &b));
    win.push(&page);
    if to_end {
        let adj = sc.vadjustment();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(600), move || adj.set_value(adj.upper()));
    }
}

fn refill(win: &Window, body: &gtk::Box) {
    let (w, b) = (win.clone(), body.clone());
    gtk::glib::idle_add_local_once(move || fill(&w, &b));
}

fn times(from: i32, to: i32) -> Vec<(String, String)> {
    (from * 2..=to * 2).map(|i| format!("{:02}:{:02}", i / 2, (i % 2) * 30)).map(|s| (s.clone(), crate::time::hm_label(&s))).collect()
}

fn fill(win: &Window, body: &gtk::Box) {
    widgets::clear(body);
    let p = prefs::load();

    // Reminders.
    let how = if !p.background {
        t("Reminders are off while BinCtrl doesn't run in the background.").to_string()
    } else if !crate::remind::wanted() {
        t("Turn on a time below and reminders for an address.").to_string()
    } else if crate::remind::via_ntfyctrl() {
        t("NtfyCtrl wakes BinCtrl at these times, so nothing keeps running in between.").to_string()
    } else {
        t("A timer of the system (systemd) starts BinCtrl briefly at these times, so nothing keeps running in between. With NtfyCtrl switched on, NtfyCtrl does it instead.").to_string()
    };
    let g = Group::new(Some(t("Reminders"))).with_footer(&format!("{how} {}", t("A reminder only comes when something is collected, and a time missed while the phone was off still reminds you if it isn't too late.")));
    let (w, b) = (win.clone(), body.clone());
    g.add(&widgets::switch_row(t("Run in the background"), Some(t("Lets BinCtrl send the reminders below while it's closed; nothing stays running in between. Off: no reminders.")), Some("system-run-symbolic"), p.background, move |v| {
        prefs::update(|p| p.background = v);
        crate::remind::apply();
        refill(&w, &b);
    }));
    let (w, b) = (win.clone(), body.clone());
    g.add(&widgets::switch_row(t("The evening before"), Some(t("What to put out tonight")), Some("weather-clear-night-symbolic"), p.remind_evening, move |v| {
        prefs::update(|p| p.remind_evening = v);
        crate::remind::apply();
        refill(&w, &b);
    }));
    if p.remind_evening {
        g.add(&widgets::choice_row(win, t("At"), Some("preferences-system-time-symbolic"), times(16, 23), p.evening_time.clone(), |v| {
            prefs::update(|p| p.evening_time = v.clone());
            crate::remind::apply();
        }));
    }
    let (w, b) = (win.clone(), body.clone());
    g.add(&widgets::switch_row(t("The morning of"), Some(t("What is collected today")), Some("daytime-sunset-symbolic"), p.remind_morning, move |v| {
        prefs::update(|p| p.remind_morning = v);
        crate::remind::apply();
        refill(&w, &b);
    }));
    if p.remind_morning {
        g.add(&widgets::choice_row(win, t("At"), Some("preferences-system-time-symbolic"), times(4, 11), p.morning_time.clone(), |v| {
            prefs::update(|p| p.morning_time = v.clone());
            crate::remind::apply();
        }));
    }
    let w = win.clone();
    let n_on = addresses::get().list.iter().filter(|a| a.remind).count();
    let n_all = addresses::get().list.len();
    g.add(&widgets::nav_row(t("Addresses"), Some(&f("Reminders for {n} of {all}", &[("n", &n_on), ("all", &n_all)])), Some("bin-bin-symbolic"), move || crate::ui::addresses::open(&w)));
    let w = win.clone();
    g.add(&widgets::button_row(t("Send a test reminder"), Some(t("The next collection of the address on screen, now")), Some("preferences-system-notifications-symbolic"), move || {
        let ok = addresses::selected().is_some_and(|a| crate::remind::send_test(&a));
        if !ok {
            w.toast(t("No collection coming up to remind you of"));
        }
    }));
    body.append(&g.root);

    // Per fraction.
    // Two with the same name: what sets them apart, else where they're collected.
    let choices = crate::doubles::choices(&crate::store::all_fractions(), |id| {
        let at = |a: &&addresses::Address| crate::store::data(&a.id).is_some_and(|d| d.collections.iter().any(|c| c.fraction == id));
        addresses::get().list.iter().filter(at).map(|a| a.title()).collect::<Vec<_>>().join(", ")
    });
    if !choices.is_empty() {
        let g = Group::new(Some(t("Remind me about"))).with_footer(t("Fractions you put out yourself. Turned off, they still show in the calendar."));
        for c in choices {
            let on = c.ids.iter().any(|id| !p.muted_fractions.contains(id));
            let ids = c.ids.clone();
            let r = widgets::switch_row(&c.fraction.name.get(), c.apart.as_deref(), None, on, move |v| {
                prefs::update(|p| {
                    p.muted_fractions.retain(|x| !ids.contains(x));
                    if !v {
                        p.muted_fractions.extend(ids.iter().cloned());
                    }
                });
            });
            r.add_prefix(&crate::logos::badge(&c.fraction, 32));
            g.add(&r);
        }
        g.add(&widgets::switch_row(t("Events"), Some(t("Special collections and campaigns of your waste company")), Some("dialog-information-symbolic"), p.remind_events, |v| {
            prefs::update(|p| p.remind_events = v);
        }));
        body.append(&g.root);
    }

    // What's shown.
    let g = Group::new(Some(t("Show")));
    g.add(&widgets::switch_row(t("Events"), Some(t("Your waste company's events in Upcoming and the calendar")), Some("dialog-information-symbolic"), p.show_events, |v| {
        prefs::update(|p| p.show_events = v);
    }));
    let weeks: Vec<(u32, String)> = [4u32, 8, 12, 26].iter().map(|w| (*w, crate::i18n::p("{n} week", "{n} weeks", *w as i64, &[]))).collect();
    g.add(&widgets::choice_row(win, t("Weeks in Upcoming"), Some("view-list-symbolic"), weeks, p.upcoming_weeks, |v| {
        prefs::update(|p| p.upcoming_weeks = v);
    }));
    g.add(&widgets::choice_row(win, t("Time"), Some("preferences-system-time-symbolic"), vec![("system".to_string(), t("Like the phone").to_string()), ("24".into(), t("24 hours").into()), ("12".into(), t("12 hours").into())], p.clock.clone(), |v| {
        prefs::update(|p| p.clock = v.clone());
    }));
    body.append(&g.root);

    // The calendar in a calendar app.
    if let Some(a) = addresses::selected() {
        let g = Group::new(Some(t("Your calendar app"))).with_footer(t("Every collection from today on, as all-day events. Adding it again later skips the ones already there."));
        let (w, a2) = (win.clone(), a.clone());
        g.add(&widgets::nav_row(t("Add to calendar"), Some(&a.title()), Some("appointment-new-symbolic"), move || crate::ui::calendar::add_to_calendar(&w, &a2)));
        let (w, a2) = (win.clone(), a.clone());
        g.add(&widgets::nav_row(t("Export as .ics file"), None, Some("document-save-symbolic"), move || crate::ui::calendar::export_ics(&w, &a2)));
        body.append(&g.root);
    }

    body.append(&backup_group(win, body).root);

    let g = Group::new(Some(t("Storage"))).with_footer(t("Each address's calendar, sorting guide, recycling parks and the logos are kept so they show without a connection."));
    let w = win.clone();
    g.add(&widgets::button_row(t("Clear saved data"), None, Some("user-trash-symbolic"), move || {
        crate::store::clear_all();
        crate::ui::home::refresh_selected(&w, true);
        w.toast(t("Cleared"));
    }));
    body.append(&g.root);

    let g = Group::new(Some(t("Appearance")));
    let themes = vec![("system".to_string(), t("Follow system").to_string()), ("dark".into(), t("Dark").into()), ("light".into(), t("Light").into()), ("black".into(), t("Pure black").into())];
    g.add(&widgets::choice_row(win, t("Theme"), Some("preferences-desktop-appearance-symbolic"), themes, p.theme.clone(), |v| {
        prefs::update(|p| p.theme = v.clone());
        crate::theme::apply(&v);
    }));
    g.add(&widgets::switch_row(t("Colour from wallpaper"), Some(t("Use your wallpaper's colour as the accent instead of this app's own")), Some("preferences-color-symbolic"), p.wallpaper_colour, |on| {
        let p = prefs::update(|p| p.wallpaper_colour = on);
        crate::theme::set_options(p.wallpaper_colour, p.reduce_transparency);
    }));
    g.add(&widgets::switch_row(t("Reduce transparency"), Some(t("Solid panels instead of glass, nothing blurred")), Some("view-reveal-symbolic"), p.reduce_transparency, |on| {
        let p = prefs::update(|p| p.reduce_transparency = on);
        crate::theme::set_options(p.wallpaper_colour, p.reduce_transparency);
    }));
    body.append(&g.root);

    let lock_on = lock::enabled();
    let g = Group::new(Some(t("Privacy and security")));
    if lock_on {
        g.set_footer(Some(t("While BinCtrl is locked, nothing is shown. Reminders still come, so turn them off if they shouldn't show.")));
    }
    let w = win.clone();
    g.add(&widgets::switch_row(t("App lock"), Some(t("Ask for an app PIN (and optionally your fingerprint) when opening BinCtrl")), Some("system-lock-screen-symbolic"), lock_on, move |on| {
        let w2 = w.clone();
        crate::ui::lock::pin_request(&w, if on { Request::Enable } else { Request::Disable }, move || w2.toast(t("Saved")));
    }));
    if lock_on {
        let w = win.clone();
        g.add(&widgets::nav_row(t("Change app PIN"), Some(&f("At least {a0} digits, separate from your phone's PIN", &[("a0", &lock::PIN_MIN)])), Some("dialog-password-symbolic"), move || {
            let w2 = w.clone();
            crate::ui::lock::pin_request(&w, Request::Change, move || w2.toast(t("Saved")));
        }));
        let fp = adw::SwitchRow::builder().title(t("Unlock with fingerprint")).subtitle(t("Only strong biometrics such as your fingerprint, checked by fprintd. The PIN is still needed after a restart and every 72 hours.")).active(lock::biometric_enabled()).build();
        fp.add_prefix(&widgets::row_tile("auth-fingerprint-symbolic"));
        let w = win.clone();
        fp.connect_active_notify(move |r| {
            if r.is_active() == lock::biometric_enabled() {
                return;
            }
            widgets::haptic(if r.is_active() { crate::haptic::ON } else { crate::haptic::OFF });
            if !r.is_active() {
                lock::disable_biometric();
                return;
            }
            let w2 = w.clone();
            crate::ui::lock::turn_on_finger(&w, move |ok| {
                if ok {
                    w2.toast(t("Saved"));
                }
                // (Settings was built again when the PIN page closed: this once more, with the switch as it is.)
                if let Some(p) = w2.nav().visible_page() {
                    p.emit_by_name::<()>("showing", &[]);
                }
            });
        });
        // Left without the PIN: the switch shows the real state again.
        fp.connect_map(|r| r.set_active(lock::biometric_enabled()));
        g.add(&fp);
        let opts = vec![
            ("IMMEDIATELY".to_string(), t("As soon as you leave the app").to_string()),
            ("MINUTE_1".into(), t("After 1 minute away").into()),
            ("MINUTES_5".into(), t("After 5 minutes away").into()),
            ("MINUTES_15".into(), t("After 15 minutes away").into()),
            ("HOUR_1".into(), t("After 1 hour away").into()),
            ("RESTART".into(), t("Only when the app restarts").into()),
        ];
        g.add(&widgets::choice_row(win, t("Lock again"), Some("preferences-system-time-symbolic"), opts, p.lock_timeout.clone(), |v| {
            prefs::update(|p| p.lock_timeout = v.clone());
        }));
    }
    body.append(&g.root);
}

fn today_stamp() -> (String, String) {
    let z = crate::time::Zone::local();
    let now = crate::time::now();
    let (y, mo, d, h, mi, _) = z.parts(now);
    let off = z.at(now).map(|x| x.utc_offset().as_seconds() / 60).unwrap_or(0);
    let sign = if off < 0 { '-' } else { '+' };
    (format!("{y:04}-{mo:02}-{d:02}"), format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:00{sign}{:02}:{:02}", off.abs() / 60, off.abs() % 60))
}

/// Backup and restore of addresses and settings: a JSON file you pick. Never the PIN;
/// a restore shows what it will replace and asks first.
fn backup_group(win: &Window, body: &gtk::Box) -> Group {
    let g = Group::new(Some(t("Backup and restore"))).with_footer(t("A file with your addresses and settings. Never your PIN or app lock."));
    let w = win.clone();
    g.add(&widgets::button_row(t("Back up to a file"), Some(t("Addresses and settings")), Some("document-save-symbolic"), move || {
        let (date, created) = today_stamp();
        let fd = gtk::FileDialog::builder().initial_name(format!("binctrl-backup-{date}.json")).build();
        crate::ui::lock::expect_return();
        let w2 = w.clone();
        fd.save(Some(w.widget()), gtk::gio::Cancellable::NONE, move |r| {
            let Ok(file) = r else { return };
            let Some(path) = file.path() else { return };
            // A file without them would look like a whole one, and restoring it replaces all addresses.
            if addresses::unreadable() {
                w2.toast(t("Nothing was saved: your addresses can't be read right now."));
                return;
            }
            let text = backup::export(&addresses::get(), &prefs::load(), created.clone());
            w2.toast(if crate::data::save_as::write(&path, text.as_bytes()).is_ok() { t("Saved") } else { t("Couldn't write the file") });
        });
    }));
    let (w, b) = (win.clone(), body.downgrade());
    g.add(&widgets::button_row(t("Restore from a file"), Some(t("Replaces your addresses and settings, after you confirm")), Some("document-open-symbolic"), move || {
        let fd = gtk::FileDialog::builder().build();
        crate::ui::lock::expect_return();
        let (w2, b) = (w.clone(), b.clone());
        fd.open(Some(w.widget()), gtk::gio::Cancellable::NONE, move |r| {
            let Ok(file) = r else { return };
            let Some(path) = file.path() else { return };
            let text = match std::fs::metadata(&path) {
                Ok(m) if m.len() as usize <= backup::MAX_BYTES => std::fs::read_to_string(&path).ok(),
                _ => None,
            };
            let parsed = match text {
                Some(t) => backup::parse(&t),
                None => Err(backup::ImportError::NotValid),
            };
            match parsed {
                Err(backup::ImportError::TooNew) => w2.toast(t("This file was made by a newer BinCtrl. Update the app first.")),
                Err(_) => w2.toast(t("That isn't a BinCtrl backup")),
                Ok(e) => confirm_restore(&w2, b.upgrade(), e),
            }
        });
    }));
    g
}

fn confirm_restore(win: &Window, shown: Option<gtk::Box>, e: backup::SettingsExport) {
    let current = addresses::get().list.len();
    let body = f(
        "Made on {date}.\n\nAddresses: {new} (replaces your {old})\n\nYour settings are replaced too. Your PIN and app lock stay as they are.",
        &[("date", &e.created.as_deref().map(|c| c.chars().take(10).collect::<String>()).unwrap_or_else(|| "?".into())), ("new", &e.addresses.len()), ("old", &current)],
    );
    let w = win.clone();
    widgets::confirm(win, t("Restore this backup?"), Some(&body), t("Restore"), false, move || {
        addresses::update(|d| backup::apply_addresses(d, &e));
        let p = prefs::update(|p| backup::apply_settings(p, &e.settings));
        crate::theme::apply(&p.theme);
        crate::theme::set_options(p.wallpaper_colour, p.reduce_transparency);
        crate::remind::apply();
        crate::ui::home::refresh_selected(&w, false);
        // (The page showed the old choices until it was opened again.)
        if let Some(b) = &shown {
            refill(&w, b);
        }
        w.toast(t("Restored"));
    });
}
