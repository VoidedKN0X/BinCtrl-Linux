// SPDX-License-Identifier: GPL-3.0-only
//! The sorting guide ("what goes where"): the fractions your waste company collects with what goes
//! in and what doesn't, as Recycle! has them for your address, and a search through all of it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::data::addresses;
use crate::i18n::{f, t};
use crate::logos;
use crate::model::{AddressData, GuideFraction, GuideNode};
use crate::store;
use crate::ui::widgets;
use crate::ui::window::Window;

thread_local! {
    static ENTRY: RefCell<Option<gtk::SearchEntry>> = const { RefCell::new(None) };
}

/// Fills the search (for tests and the app menu).
pub fn search(text: &str) {
    if let Some(e) = ENTRY.with(|e| e.borrow().clone()) {
        e.set_text(text);
    }
}

/// The API's rules are partly HTML (lists, line breaks, entities): plain text with bullets.
pub fn plain(html: &str) -> String {
    let mut s = html.replace("\r", "");
    for (from, to) in [("<li>", "• "), ("</li>", "\n"), ("<br>", "\n"), ("<br/>", "\n"), ("<br />", "\n"), ("</p>", "\n"), ("</ul>", "\n"), ("</div>", "\n")] {
        s = s.replace(from, to).replace(&from.to_uppercase(), to);
    }
    // Other tags go.
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = decode_entities(&out);
    // Tidy: trimmed lines, at most one empty line in a row.
    let mut lines: Vec<String> = vec![];
    for l in out.lines() {
        let l = l.trim().replace('\u{a0}', " ");
        let l = l.trim().to_string();
        if l.is_empty() && lines.last().is_none_or(|x: &String| x.is_empty()) {
            continue;
        }
        lines.push(l);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn decode_entities(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            "eacute" => Some('é'),
            "egrave" => Some('è'),
            "ecirc" => Some('ê'),
            "euml" => Some('ë'),
            "agrave" => Some('à'),
            "acirc" => Some('â'),
            "ccedil" => Some('ç'),
            "ouml" => Some('ö'),
            "uuml" => Some('ü'),
            "auml" => Some('ä'),
            "iuml" => Some('ï'),
            "icirc" => Some('î'),
            "ocirc" => Some('ô'),
            "ucirc" => Some('û'),
            "szlig" => Some('ß'),
            "hellip" => Some('…'),
            "rsquo" | "lsquo" => Some('\''),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Lower case without accents, for matching.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

pub fn tab(win: &Window) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let head = crate::ui::home::address_header(win);
    // (Otherwise nothing of what is found is left below the field.)
    crate::ui::room::only_with(win.widget(), &head);
    outer.append(&head);
    let entry = gtk::SearchEntry::builder().placeholder_text(t("What do you want to throw away?")).margin_start(20).margin_end(20).margin_top(2).margin_bottom(6).build();
    crate::ui::hint::fits(&entry);
    entry.update_property(&[gtk::accessible::Property::Label(t("What do you want to throw away?"))]);
    outer.append(&entry);
    ENTRY.with(|e| e.replace(Some(entry.clone())));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_bottom(widgets::BOTTOM_CLEARANCE);
    outer.append(&widgets::scroll(&body));
    let fill: Rc<dyn Fn()> = {
        let (w, b, e) = (win.clone(), body.clone(), entry.clone());
        Rc::new(move || {
            widgets::clear(&b);
            render(&w, &b, &e.text());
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
    entry.set_search_delay(250);
    let f2 = fill.clone();
    entry.connect_search_changed(move |_| f2());
    outer.upcast()
}

/// Every leaf of a fraction's tree (the nodes that say what goes in), with the path to it.
pub fn leaves<'a>(nodes: &'a [GuideNode], path: &mut Vec<&'a GuideNode>, out: &mut Vec<Vec<&'a GuideNode>>) {
    for n in nodes {
        path.push(n);
        if n.children.is_empty() {
            out.push(path.clone());
        } else {
            leaves(&n.children, path, out);
        }
        path.pop();
    }
}

fn count_leaves(g: &GuideFraction) -> usize {
    let mut out = vec![];
    leaves(&g.nodes, &mut vec![], &mut out);
    out.iter().filter(|p| p.last().is_some_and(|n| n.has_rules())).count()
}

fn render(win: &Window, body: &gtk::Box, query: &str) {
    let Some((_, d)) = crate::ui::upcoming::empty_state(win, body) else { return };
    if d.guide.is_empty() {
        body.append(&widgets::empty("bin-recycle-symbolic", t("No sorting guide"), Some(t("Recycle! has no sorting guide for this address yet. Refresh to try again."))));
        return;
    }
    let q = fold(query.trim());
    if q.chars().count() >= 2 {
        search_results(win, body, &d, &q);
        return;
    }
    let g = widgets::Group::new(Some(t("Fractions"))).with_footer(t("As your waste company sorts them. Tap one to see what goes in and what doesn't."));
    for (i, apart) in crate::doubles::entries(&d.guide) {
        let gf = &d.guide[i];
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        row.add_css_class("collection-row");
        row.append(&logos::badge(&gf.fraction, 40));
        let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
        names.set_hexpand(true);
        names.set_valign(gtk::Align::Center);
        names.append(&gtk::Label::builder().label(gf.fraction.name.get()).xalign(0.0).wrap(true).css_classes(["fraction-name"]).build());
        if let Some(a) = &apart {
            names.append(&gtk::Label::builder().label(a).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(if crate::ui::widgets::large_text() { 6 } else { 2 }).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
        }
        let n = count_leaves(gf);
        if n > 1 {
            names.append(&gtk::Label::builder().label(crate::i18n::p("{n} kind", "{n} kinds", n as i64, &[])).xalign(0.0).css_classes(["tile-sub"]).build());
        }
        row.append(&names);
        row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        let w = win.clone();
        g.add(&widgets::row_button(&row, move || open_fraction_at(&w, i)));
    }
    body.append(&g.root);
}

fn search_results(win: &Window, body: &gtk::Box, d: &Rc<AddressData>, q: &str) {
    let mut yes = vec![];
    let mut no = vec![];
    let entries = crate::doubles::entries(&d.guide);
    for (fi, _) in &entries {
        let (fi, gf) = (*fi, &d.guide[*fi]);
        let mut list = vec![];
        leaves(&gf.nodes, &mut vec![], &mut list);
        for (li, path) in list.iter().enumerate() {
            let Some(leaf) = path.last() else { continue };
            let names: String = path.iter().map(|n| format!("{} {} ", n.title.get(), n.subtitle.get())).collect::<String>() + &gf.fraction.name.get();
            let hit_in = fold(&names).contains(q) || fold(&plain(&leaf.includes.get())).contains(q) || fold(&plain(&leaf.information.get())).contains(q);
            if hit_in {
                yes.push((fi, li));
            } else if fold(&plain(&leaf.excludes.get())).contains(q) {
                no.push((fi, li));
            }
        }
    }
    if yes.is_empty() && no.is_empty() {
        body.append(&widgets::empty("system-search-symbolic", t("Nothing found"), Some(t("Try another word, or look through the fractions. When in doubt, ask your waste company."))));
        return;
    }
    for (title, list, warn) in [(t("Goes in"), yes, false), (t("Doesn't go in"), no, true)] {
        if list.is_empty() {
            continue;
        }
        let g = widgets::Group::new(Some(title));
        for (fi, li) in list.into_iter().take(40) {
            let gf = &d.guide[fi];
            let mut paths = vec![];
            leaves(&gf.nodes, &mut vec![], &mut paths);
            let path = &paths[li];
            let leaf = path.last().copied().cloned().unwrap_or_default();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
            row.add_css_class("collection-row");
            row.append(&logos::badge(&gf.fraction, 36));
            let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
            names.set_hexpand(true);
            names.set_valign(gtk::Align::Center);
            let title = path.iter().map(|n| n.title.get()).filter(|s| !s.is_empty() && *s != gf.fraction.name.get()).collect::<Vec<_>>().join(" › ");
            let apart = entries.iter().find(|(i, _)| *i == fi).and_then(|(_, a)| a.clone()).filter(|a| *a != title);
            let line = [Some(gf.fraction.name.get()), apart, Some(title).filter(|t| !t.is_empty())].into_iter().flatten().collect::<Vec<_>>().join(" › ");
            names.append(&gtk::Label::builder().label(line).xalign(0.0).wrap(true).css_classes(["fraction-name"]).build());
            let hint = snippet(&if warn { plain(&leaf.excludes.get()) } else { plain(&leaf.includes.get()) }, q);
            if !hint.is_empty() {
                let l = gtk::Label::builder().label(if warn { f("Not here: {text}", &[("text", &hint)]) } else { hint }).xalign(0.0).wrap(true).lines(if crate::ui::widgets::large_text() { 9 } else { 3 }).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build();
                if warn {
                    l.add_css_class("changed-text");
                }
                names.append(&l);
            }
            row.append(&names);
            let (w, fr, node) = (win.clone(), gf.fraction.clone(), leaf.clone());
            g.add(&widgets::row_button(&row, move || open_node(&w, &fr, &node)));
        }
        body.append(&g.root);
    }
}

/// The part of `text` around the first match of `q` (folded), one line.
fn snippet(text: &str, q: &str) -> String {
    for line in text.lines() {
        if fold(line).contains(q) {
            return line.trim_start_matches("• ").to_string();
        }
    }
    text.lines().next().unwrap_or_default().trim_start_matches("• ").chars().take(120).collect()
}

/// Opens the n-th fraction of the guide.
pub fn open_fraction_at(win: &Window, i: usize) {
    let Some(a) = addresses::selected() else { return };
    let Some(d) = store::data(&a.id) else { return };
    let Some(gf) = d.guide.get(i).cloned() else { return };
    // A fraction with a single entry: that entry straight away.
    if gf.nodes.len() == 1 && gf.nodes[0].children.is_empty() {
        open_node(win, &gf.fraction, &gf.nodes[0]);
        return;
    }
    open_list(win, &gf.fraction, &gf.fraction.name.get(), &gf.nodes);
}

pub fn node_title(n: &GuideNode) -> String {
    let t2 = n.title.get();
    if t2.is_empty() { n.subtitle.get() } else { t2 }
}

/// A level of the tree: its nodes as rows.
fn open_list(win: &Window, fr: &crate::model::Fraction, title: &str, nodes: &[GuideNode]) {
    let body = widgets::column();
    body.append(&fraction_head(fr, None));
    let g = widgets::Group::new(None);
    for n in nodes {
        let sub = n.subtitle.get();
        let sub = if sub == node_title(n) { String::new() } else { sub };
        let (w, fr2, n2) = (win.clone(), fr.clone(), n.clone());
        g.add(&widgets::nav_row(&node_title(n), Some(&sub), None, move || {
            if n2.children.is_empty() {
                open_node(&w, &fr2, &n2);
            } else {
                open_list(&w, &fr2, &node_title(&n2), &n2.children);
            }
        }));
    }
    body.append(&g.root);
    let (page, _) = widgets::page(title, &widgets::scroll(&body));
    win.push(&page);
}

/// The fraction's badge and name, large.
fn fraction_head(fr: &crate::model::Fraction, sub: Option<&str>) -> gtk::Box {
    let head = gtk::Box::builder().spacing(16).margin_start(20).margin_end(20).margin_top(10).margin_bottom(6).build();
    head.append(&logos::badge(fr, 64));
    let names = gtk::Box::new(gtk::Orientation::Vertical, 4);
    names.set_valign(gtk::Align::Center);
    names.append(&gtk::Label::builder().label(fr.name.get()).xalign(0.0).wrap(true).css_classes(["title-2"]).build());
    if let Some(s) = sub.filter(|s| !s.is_empty()) {
        names.append(&gtk::Label::builder().label(s).xalign(0.0).wrap(true).css_classes(["dim-label"]).build());
    }
    head.append(&names);
    head
}

/// One entry: its picture, what goes in, what doesn't, good to know, and a link.
pub fn open_node(win: &Window, fr: &crate::model::Fraction, n: &GuideNode) {
    let body = widgets::column();
    let title = node_title(n);
    let sub = if title == fr.name.get() { n.subtitle.get() } else { title.clone() };
    body.append(&fraction_head(fr, Some(&sub)));
    let img = n.image.get();
    if !img.is_empty() {
        let pic = logos::picture(&img, 160);
        pic.set_margin_start(20);
        pic.set_margin_end(20);
        pic.set_margin_top(8);
        body.append(&pic);
    }
    for (label, text, icon, css) in [
        (t("What goes in"), &n.includes, "object-select-symbolic", "ok-text"),
        (t("What doesn't"), &n.excludes, "window-close-symbolic", "error-text"),
        (t("Good to know"), &n.information, "dialog-information-symbolic", "accent-text"),
    ] {
        let txt = plain(&text.get());
        if txt.is_empty() || txt == "/" || txt == "-" {
            continue;
        }
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        head.append(&gtk::Image::builder().icon_name(icon).css_classes([css]).build());
        head.append(&gtk::Label::builder().label(label).xalign(0.0).css_classes(["rule-title"]).build());
        card.append(&head);
        card.append(&widgets::text(&txt, &["rule-text"]));
        let c = widgets::card(&card, true);
        c.set_margin_start(20);
        c.set_margin_end(20);
        c.set_margin_top(12);
        body.append(&c);
    }
    if !n.has_rules() {
        body.append(&widgets::empty("dialog-information-symbolic", t("No details"), Some(t("Recycle! has no details for this one."))));
    }
    let link = n.link.get();
    if link.starts_with("https://") || link.starts_with("http://") {
        let w = win.clone();
        let b = widgets::secondary(t("More info"), Some("web-browser-symbolic"), move |_| widgets::open_url(&w, &link));
        b.set_margin_start(20);
        b.set_margin_end(20);
        b.set_margin_top(16);
        body.append(&b);
    }
    let (page, _) = widgets::page(&fr.name.get(), &widgets::scroll(&body));
    win.push(&page);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text() {
        assert_eq!(plain("<ul><li>Bottles &amp; flasks</li><li>Cans<br>&nbsp;</li></ul>"), "• Bottles & flasks\n• Cans");
        assert_eq!(plain("Glas\n\n\nPorselein"), "Glas\n\nPorselein");
        assert_eq!(fold("Hittebestendig GLÄS é"), "hittebestendig glas e");
        assert_eq!(decode_entities("a &#233; &#x41; &foo; &"), "a é A &foo; &");
    }
}
