// SPDX-License-Identifier: GPL-3.0-only
//! Reminders: the evening before a collection (at the time you choose) and/or the morning of it, per
//! address and per fraction. BinCtrl doesn't stay running for them:
//! - with NtfyCtrl (the Ctrl apps' shared background service) switched on, BinCtrl registers two
//!   daily checks with it; NtfyCtrl wakes BinCtrl without a window at those times, BinCtrl looks at
//!   its kept calendar (refreshed when it's older than 12 hours), notifies and ends again;
//! - otherwise a systemd user timer does the same: at those times it runs `binctrl --remind`, which
//!   notifies and ends.
//!
//! A reminder is only sent within its window (evening: from its time to midnight; morning: from its
//! time to noon), once per address and day, so a check that runs late after the phone was off
//! doesn't remind about a collection that's already gone.

use std::cell::RefCell;
use std::collections::BTreeSet;

use gtk::prelude::*;
use gtk::{gio, glib};
use serde::{Deserialize, Serialize};

use crate::data::addresses::{self, Address};
use crate::data::prefs;
use crate::i18n::{f, t};
use crate::model::AddressData;
use crate::ntfyctrl;
use crate::time::{self, Date};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Evening,
    Morning,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "evening" => Some(Kind::Evening),
            "morning" => Some(Kind::Morning),
            _ => None,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Kind::Evening => "evening",
            Kind::Morning => "morning",
        }
    }
}

thread_local! {
    static APP: RefCell<Option<gio::Application>> = const { RefCell::new(None) };
    /// Notifications this process sent (test instances take them back before they end).
    static SENT: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

pub fn init(app: &impl IsA<gio::Application>) {
    APP.with(|a| a.replace(Some(app.upcast_ref::<gio::Application>().clone())));
}

fn app() -> Option<gio::Application> {
    APP.with(|a| a.borrow().clone())
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct RemindState {
    /// "evening:<address>:<date>" of reminders already sent (pruned after a few days).
    sent: Vec<String>,
    last_check: i64,
}

fn state_path() -> std::path::PathBuf {
    prefs::dir().join("remind-state.json")
}

fn load_state() -> RemindState {
    std::fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_state(s: &RemindState) {
    if let Ok(j) = serde_json::to_vec_pretty(s) {
        prefs::write_private(&state_path(), &j);
    }
}

fn minutes(s: &str, fallback: i32) -> i32 {
    time::parse_hm(s).map(|(h, m)| h * 60 + m).unwrap_or(fallback)
}

/// The kind of reminder due now, if any: the evening one from its time to midnight, the morning one
/// from its time to noon (or four hours when it's set after noon).
pub fn due_now(p: &prefs::Prefs, now_min: i32) -> Option<Kind> {
    let ev = minutes(&p.evening_time, 19 * 60);
    let mo = minutes(&p.morning_time, 6 * 60 + 30);
    let mo_end = if mo < 12 * 60 { 12 * 60 } else { (mo + 240).min(24 * 60) };
    if p.remind_morning && now_min >= mo && now_min < mo_end {
        return Some(Kind::Morning);
    }
    if p.remind_evening && now_min >= ev {
        return Some(Kind::Evening);
    }
    None
}

/// What one reminder says: title and body, or None when nothing is due for the day.
pub fn compose(kind: Kind, a: &Address, d: &AddressData, day: Date, p: &prefs::Prefs, several: bool) -> Option<(String, String)> {
    let items = d.on(day);
    let mut names = vec![];
    let mut notes = vec![];
    for c in &items {
        if c.is_cancelled() {
            continue;
        }
        if let Some(e) = &c.event {
            if p.remind_events && p.show_events && !e.title.is_empty() {
                names.push(e.title.get());
            }
            continue;
        }
        if p.muted_fractions.contains(&c.fraction) {
            continue;
        }
        let Some(fr) = d.fraction(&c.fraction) else { continue };
        let name = fr.name.get();
        if let Some(from) = c.moved_from.as_deref().and_then(Date::parse) {
            let why = c.reason.get();
            notes.push(if why.is_empty() {
                f("{fraction} comes instead of on {day}.", &[("fraction", &name), ("day", &time::date_label(from))])
            } else {
                f("{fraction} comes instead of on {day} ({reason}).", &[("fraction", &name), ("day", &time::date_label(from)), ("reason", &why)])
            });
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return None;
    }
    let list = join_names(&names);
    let title = match kind {
        Kind::Evening => f("Tomorrow: {fractions}", &[("fractions", &list)]),
        Kind::Morning => f("Today: {fractions}", &[("fractions", &list)]),
    };
    let mut body = match kind {
        Kind::Evening => t("Put it out this evening.").to_string(),
        Kind::Morning => t("It's collected today.").to_string(),
    };
    if several || a.nickname.is_some() {
        body = format!("{} · {}", a.title(), body);
    }
    for n in notes {
        body.push('\n');
        body.push_str(&n);
    }
    Some((title, body))
}

/// "PMD, Paper-cardboard and Residual waste".
pub fn join_names(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => f("{list} and {last}", &[("list", &names[..n - 1].join(", ")), ("last", &names[n - 1])]),
    }
}

fn send(id: &str, title: &str, body: &str, target: &str) {
    let Some(app) = app() else { return };
    let mut n = ntfyctrl::Note::new(title);
    if !body.is_empty() {
        n.set_body(Some(body));
    }
    n.set_priority(gio::NotificationPriority::High);
    // The installed app icon (a test instance has no icon of its own).
    n.set_icon(&gio::ThemedIcon::new("com.vknxworks.BinCtrl"));
    n.set_default_action_and_target_value("app.open", Some(&target.to_variant()));
    ntfyctrl::send(&app, Some(id), &n);
    SENT.with(|s| s.borrow_mut().insert(id.to_string()));
}

/// Takes back every notification this process sent (test instances do this before they end).
pub fn withdraw_all() {
    let Some(app) = app() else { return };
    let ids: Vec<String> = SENT.with(|s| std::mem::take(&mut *s.borrow_mut()).into_iter().collect());
    for id in ids {
        ntfyctrl::withdraw_now(&app, &id);
    }
    // Make sure the desktop has it before a short-lived process ends.
    if let Ok(c) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        let _ = c.flush_sync(gio::Cancellable::NONE);
    }
}

/// Checks and sends what's due. `kind` None: whatever is due now; with `force` the time window and
/// "already sent" are ignored (Settings → Send a test reminder, and tests). `done(sent)` gets how many
/// reminders went out.
pub fn check(kind: Option<Kind>, force: bool, done: impl FnOnce(usize) + 'static) {
    let p = prefs::load();
    let now_min = time::minutes_now();
    let due = due_now(&p, now_min);
    let kind = match (kind, due) {
        (Some(k), _) if force => k,
        // Woken for one kind: only when it's (still) its time.
        (Some(k), Some(d)) if k == d => k,
        (None, Some(d)) => d,
        _ => {
            done(0);
            return;
        }
    };
    let today = time::today();
    let day = if kind == Kind::Evening { today.add(1) } else { today };
    let list: Vec<Address> = addresses::get().list.into_iter().filter(|a| a.remind || force).collect();
    let several = addresses::get().list.len() > 1;
    crate::rt::spawn_local(async move {
        let mut st = load_state();
        let mut sent = 0;
        for a in &list {
            let key = format!("{}:{}:{}", kind.key(), a.id, day.iso());
            if !force && st.sent.contains(&key) {
                continue;
            }
            let Some(d) = crate::store::fresh(&a.id).await else { continue };
            let p = prefs::load();
            if let Some((title, body)) = compose(kind, a, &d, day, &p, several) {
                send(&format!("remind-{}", a.id), &title, &body, &format!("day/{}/{}", day.iso(), a.id));
                sent += 1;
            }
            if !force {
                st.sent.push(key);
            }
        }
        // Forget what's older than a few days.
        let cutoff = today.add(-3).iso();
        st.sent.retain(|k| k.rsplit(':').next().is_some_and(|d| d >= cutoff.as_str()));
        st.last_check = time::now();
        save_state(&st);
        done(sent);
    });
}

/// NtfyCtrl woke BinCtrl for one of its daily checks.
pub fn on_wake(trigger: ntfyctrl::Trigger, work: ntfyctrl::Work) {
    let kind = match &trigger {
        ntfyctrl::Trigger::CheckKind(k) => Kind::parse(k),
        _ => None,
    };
    check(kind, false, move |_| work.finish());
}

// ---------------------------------------------------------------- scheduling

/// Reminders are on for at least one address and one time.
pub fn wanted() -> bool {
    let p = prefs::load();
    (p.remind_evening || p.remind_morning) && addresses::get().list.iter().any(|a| a.remind)
}

/// How reminders are delivered now, for Settings.
pub fn via_ntfyctrl() -> bool {
    ntfyctrl::in_use()
}

fn registration(p: &prefs::Prefs) -> ntfyctrl::Registration {
    let mut extra = vec![];
    if p.remind_evening {
        extra.push(ntfyctrl::Extra { kind: "evening".into(), every_min: 0, first_after_s: 60, daily_at_min: Some(minutes(&p.evening_time, 19 * 60) as u32) });
    }
    if p.remind_morning {
        extra.push(ntfyctrl::Extra { kind: "morning".into(), every_min: 0, first_after_s: 60, daily_at_min: Some(minutes(&p.morning_time, 6 * 60 + 30) as u32) });
    }
    ntfyctrl::Registration {
        name: "BinCtrl",
        enabled: wanted(),
        topics: vec![],
        check_every_min: 0,
        first_check_after_s: 0,
        push_min_gap_s: 0,
        extra_checks: extra,
        resident: false,
        background_args: vec![],
        categories: vec![("evening".into(), t("The evening before").into(), p.remind_evening), ("morning".into(), t("The morning of").into(), p.remind_morning)],
        settings_action: "app.open::settings".into(),
    }
}

/// Where the systemd user units go (BINCTRL_SYSTEMD_DIR for tests; systemd reads ~/.config/systemd/user).
fn unit_dir() -> std::path::PathBuf {
    match std::env::var("BINCTRL_SYSTEMD_DIR") {
        Ok(d) if !d.is_empty() => d.into(),
        _ => glib::user_config_dir().join("systemd").join("user"),
    }
}

pub fn unit_name() -> &'static str {
    if crate::is_test() { "binctrl-test-reminders" } else { "binctrl-reminders" }
}

/// Runs `systemctl --user` with each set of arguments in turn, on a thread of its own.
fn systemctl(steps: Vec<Vec<String>>, then: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        for args in steps {
            let _ = std::process::Command::new("systemctl").arg("--user").args(&args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        }
        then();
    });
}

/// The timer and its service: `binctrl --remind` at both times (Persistent: a time missed while the
/// phone was off runs at the next start, and `--remind` then only sends what is still due).
fn timer_units(p: &prefs::Prefs) -> (String, String) {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "binctrl".into());
    let mut env = String::new();
    if crate::is_test() {
        for (k, v) in std::env::vars() {
            let hook = ["BINCTRL_IMPORT", "BINCTRL_PAGE", "BINCTRL_TAB", "BINCTRL_QUIT_AFTER", "BINCTRL_ADD"].contains(&k.as_str());
            let keep = (k.starts_with("BINCTRL_") && !hook) || (k.starts_with("XDG_") && k.ends_with("_HOME")) || k == "HOME" || k == "LANG" || k == "LANGUAGE";
            if keep && !v.contains('\n') && !v.contains('"') {
                env.push_str(&format!("Environment=\"{k}={v}\"\n"));
            }
        }
    }
    let mut cal = String::new();
    for (on, at) in [(p.remind_evening, &p.evening_time), (p.remind_morning, &p.morning_time)] {
        if let (true, Some((h, m))) = (on, time::parse_hm(at)) {
            cal.push_str(&format!("OnCalendar=*-*-* {h:02}:{m:02}:00\n"));
        }
    }
    let timer = format!("[Unit]\nDescription=BinCtrl: waste collection reminders\n\n[Timer]\n{cal}Persistent=true\nAccuracySec=30s\n\n[Install]\nWantedBy=timers.target\n");
    let service = format!("[Unit]\nDescription=BinCtrl: waste collection reminders\n\n[Service]\nType=oneshot\n{env}ExecStart=\"{exe}\" --remind\nTimeoutStartSec=120\n");
    (timer, service)
}

fn set_timer(on: bool) {
    let dir = unit_dir();
    let name = unit_name().to_string();
    let (tf, sf) = (dir.join(format!("{name}.timer")), dir.join(format!("{name}.service")));
    if !on {
        if tf.exists() || sf.exists() {
            // Stopped first, then the files go, then systemd forgets it.
            let timer = format!("{name}.timer");
            systemctl(vec![vec!["disable".into(), "--now".into(), timer.clone()]], move || {
                let _ = std::fs::remove_file(&tf);
                let _ = std::fs::remove_file(&sf);
                // Only when nothing else is in it (enabling the timer made it).
                let _ = std::fs::remove_dir(dir.join("timers.target.wants"));
                for args in [vec!["daemon-reload".to_string()], vec!["reset-failed".into(), timer.clone()], vec!["reset-failed".into(), format!("{name}.service")]] {
                    let _ = std::process::Command::new("systemctl").arg("--user").args(&args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
                }
            });
        }
        return;
    }
    let (timer, service) = timer_units(&prefs::load());
    let same = std::fs::read_to_string(&tf).ok().as_deref() == Some(timer.as_str()) && std::fs::read_to_string(&sf).ok().as_deref() == Some(service.as_str());
    if same {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    if std::fs::write(&tf, timer).is_ok() && std::fs::write(&sf, service).is_ok() {
        // Reload, then (re)start the timer so the new times count.
        systemctl(vec![vec!["daemon-reload".into()], vec!["enable".into(), format!("{name}.timer")], vec!["restart".into(), format!("{name}.timer")]], || {});
    }
}

/// Puts the schedule in line with the settings: NtfyCtrl's daily checks, or the systemd timer, or
/// nothing.
pub fn apply() {
    let want = wanted();
    if ntfyctrl::in_use() {
        set_timer(false);
        if want {
            ntfyctrl::register(&registration(&prefs::load()));
        } else {
            ntfyctrl::unregister();
        }
    } else {
        ntfyctrl::unregister();
        set_timer(want);
    }
}

/// Settings → "Send a test reminder": the next collection of the address on screen, now.
pub fn send_test(a: &Address) -> bool {
    let Some(d) = crate::store::data(&a.id) else { return false };
    let today = time::today();
    let p = prefs::load();
    let Some(day) = d.days_from(today).into_iter().find(|day| d.on(*day).iter().any(|c| !c.is_cancelled() && !c.is_event())) else { return false };
    let mut p2 = p.clone();
    p2.muted_fractions.clear();
    let kind = if day == today { Kind::Morning } else { Kind::Evening };
    let Some((mut title, body)) = compose(kind, a, &d, day, &p2, true) else { return false };
    if day.days() - today.days() > 1 {
        title = format!("{} · {}", time::date_label(day), title.split_once(": ").map(|x| x.1).unwrap_or(&title));
    }
    send(&format!("remind-{}", a.id), &title, &body, &format!("day/{}/{}", day.iso(), a.id));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows() {
        let mut p = prefs::Prefs { remind_evening: true, remind_morning: true, ..Default::default() };
        assert_eq!(due_now(&p, 19 * 60), Some(Kind::Evening));
        assert_eq!(due_now(&p, 23 * 60 + 59), Some(Kind::Evening));
        assert_eq!(due_now(&p, 18 * 60), None);
        assert_eq!(due_now(&p, 6 * 60 + 30), Some(Kind::Morning));
        assert_eq!(due_now(&p, 13 * 60), None);
        p.remind_morning = false;
        assert_eq!(due_now(&p, 7 * 60), None);
        assert_eq!(join_names(&["A".into(), "B".into(), "C".into()]), "A, B and C");
    }
}
