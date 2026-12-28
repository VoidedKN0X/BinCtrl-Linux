// SPDX-License-Identifier: GPL-3.0-only
//! You, opened from the profile button: your addresses at a glance, settings, where the data comes
//! from, and about.

use adw::prelude::*;

use crate::data::addresses;
use crate::i18n::{f, p, t};
use crate::ui::widgets::{self, Group};
use crate::ui::window::Window;

const SPONSOR_URL: &str = "https://github.com/sponsors/VoidedKN0X";
const REPO_URL: &str = "https://github.com/VoidedKN0X/BinCtrl-Linux";
const ISSUES_URL: &str = "https://github.com/VoidedKN0X/BinCtrl-Linux/issues";
const LICENCE_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";

pub fn open(win: &Window) {
    let body = widgets::column();
    let header = gtk::Box::builder().spacing(16).margin_start(20).margin_end(20).margin_top(10).margin_bottom(12).build();
    let badge = gtk::Image::builder().icon_name("bin-bin-symbolic").pixel_size(32).css_classes(["icon-tile"]).build();
    badge.set_size_request(68, 68);
    badge.set_valign(gtk::Align::Center);
    header.append(&badge);
    let names = gtk::Box::new(gtk::Orientation::Vertical, 4);
    names.set_valign(gtk::Align::Center);
    names.append(&gtk::Label::builder().label("BinCtrl").xalign(0.0).css_classes(["title-2"]).build());
    // Wraps at large text in German and French ("1 Adresse · Erinnerungen aus") instead of widening the page.
    let count = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["mono", "dim-label"]).build();
    names.append(&count);
    header.append(&names);
    body.append(&header);
    let fill_count = {
        let count = count.clone();
        move || {
            let n = addresses::get().list.len() as i64;
            let on = if crate::remind::wanted() { t("reminders on") } else { t("reminders off") };
            count.set_label(&format!("{} · {}", p("{n} address", "{n} addresses", n, &[]), on));
        }
    };
    fill_count();
    addresses::watch(&count, fill_count);

    let g = Group::new(Some(t("App")));
    let w = win.clone();
    g.add(&widgets::nav_row(t("Settings"), Some(t("Reminders, calendar app, appearance, app lock")), Some("emblem-system-symbolic"), move || crate::ui::settings::open(&w, false)));
    let w = win.clone();
    g.add(&widgets::nav_row(t("Addresses"), Some(t("Add, rename, reorder, reminders")), Some("bin-bin-symbolic"), move || crate::ui::addresses::open(&w)));
    body.append(&g.root);

    let g = Group::new(Some(t("Where the data comes from"))).with_footer(t("No account, no tracking: BinCtrl asks Recycle! only for your addresses' postcodes, streets and house numbers. BinCtrl is not made or endorsed by Fost Plus."));
    for (title, sub, url) in [
        ("Recycle! (Fost Plus)", t("Collection calendars, the sorting guide, recycling parks and collection points, as on recycleapp.be"), "https://www.recycleapp.be/"),
        (t("Your waste company"), t("Changes, holidays and events come from them through Recycle!"), "https://www.fostplus.be/"),
        ("GeoNames", t("Place names for finding your town by name (CC BY 4.0)"), "https://www.geonames.org/"),
    ] {
        let w = win.clone();
        g.add(&widgets::nav_row(title, Some(sub), Some("web-browser-symbolic"), move || widgets::open_url(&w, url)));
    }
    body.append(&g.root);

    let about = Group::new(Some(t("About")));
    for (title, sub, icon, url) in [
        (t("Report a bug"), t("Found a problem or have an idea? Open an issue on GitHub"), "dialog-warning-symbolic", ISSUES_URL),
        (t("Source code"), "github.com/VoidedKN0X/BinCtrl-Linux", "text-x-generic-symbolic", REPO_URL),
        (t("Licence"), t("GNU General Public License v3.0"), "x-office-document-symbolic", LICENCE_URL),
    ] {
        let w = win.clone();
        about.add(&widgets::nav_row(title, Some(sub), Some(icon), move || widgets::open_url(&w, url)));
    }
    body.append(&about.root);

    // Donations: the one accent button on the page.
    let w = win.clone();
    let support = widgets::cta(t("Support BinCtrl"), Some("starred-symbolic"), move |_| widgets::open_url(&w, SPONSOR_URL));
    support.set_margin_start(20);
    support.set_margin_end(20);
    support.set_margin_top(16);
    body.append(&support);
    let sub = widgets::text(t("BinCtrl is free and open source. Sponsor development on GitHub"), &["dim-label", "caption"]);
    sub.set_justify(gtk::Justification::Center);
    sub.set_xalign(0.5);
    sub.set_margin_top(8);
    sub.set_margin_start(20);
    sub.set_margin_end(20);
    body.append(&sub);
    for s in [f("BinCtrl {a0} · VKNXWorks", &[("a0", &env!("CARGO_PKG_VERSION"))]).to_uppercase(), t("GOOGLE-FREE · TELEMETRY-FREE · AARCH64").to_string()] {
        body.append(&gtk::Label::builder().label(s).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).justify(gtk::Justification::Center).css_classes(["ctrl-label"]).margin_top(10).margin_start(20).margin_end(20).build());
    }
    let (page, _) = widgets::page(t("You"), &widgets::scroll(&body));
    win.push(&page);
}
