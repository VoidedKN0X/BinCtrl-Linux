// SPDX-License-Identifier: GPL-3.0-only
//! The fractions' logos and the sorting guide's pictures from assets.recycleapp.be: fetched once,
//! kept in ~/.cache/binctrl/assets, shown from there (also offline).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::model::Fraction;
use crate::rt;

thread_local! {
    static TEXTURES: RefCell<HashMap<String, gdk::Texture>> = RefCell::new(HashMap::new());
    static WAITING: RefCell<HashMap<String, Vec<Rc<dyn Fn(&gdk::Texture)>>>> = RefCell::new(HashMap::new());
    static FAILED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

fn dir() -> std::path::PathBuf {
    crate::store::dir().join("assets")
}

fn file(path: &str) -> std::path::PathBuf {
    let safe: String = path.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == '@' { c } else { '_' }).collect();
    dir().join(safe)
}

pub fn forget_all() {
    TEXTURES.with(|t| t.borrow_mut().clear());
    FAILED.with(|f| f.borrow_mut().clear());
}

/// The picture in these bytes, kept for the next time. A small drawing (SVG) is kept as it looks, so no drawing is ever read
/// while a page is made. (Off the main thread.)
fn open(path: &str, bytes: &[u8]) -> Option<gdk::Texture> {
    let drawing = !crate::picsize::sent_opens(bytes);
    if drawing && !crate::plain_svg::plain(bytes) {
        return None;
    }
    let t = gdk::Texture::from_bytes(&glib::Bytes::from(bytes)).ok()?;
    if drawing {
        crate::data::prefs::write_private(&file(path), &t.save_to_png_bytes());
    } else {
        crate::data::prefs::write_private(&file(path), bytes);
    }
    Some(t)
}

/// Calls `f` with the picture at `path` (at once when it's known, else once it's loaded).
pub fn with(path: &str, f: impl Fn(&gdk::Texture) + 'static) {
    if path.is_empty() {
        return;
    }
    if let Some(t) = TEXTURES.with(|t| t.borrow().get(path).cloned()) {
        f(&t);
        return;
    }
    if let Some(t) = Some(file(path)).filter(|p| crate::picsize::file_opens(p, crate::picsize::SENT)).and_then(|p| gdk::Texture::from_filename(p).ok()) {
        TEXTURES.with(|m| m.borrow_mut().insert(path.to_string(), t.clone()));
        f(&t);
        return;
    }
    if FAILED.with(|x| x.borrow().contains(path)) {
        return;
    }
    let first = WAITING.with(|w| {
        let mut w = w.borrow_mut();
        let list = w.entry(path.to_string()).or_default();
        list.push(Rc::new(f));
        list.len() == 1
    });
    if !first {
        return;
    }
    let path = path.to_string();
    rt::spawn_local(async move {
        let p2 = path.clone();
        let tex = rt::run(async move {
            let bytes = crate::api::asset(p2.clone()).await.ok()?;
            tokio::task::spawn_blocking(move || open(&p2, &bytes)).await.ok().flatten()
        })
        .await;
        let waiting = WAITING.with(|w| w.borrow_mut().remove(&path)).unwrap_or_default();
        match tex {
            Some(t) => {
                TEXTURES.with(|m| m.borrow_mut().insert(path.clone(), t.clone()));
                for f in waiting {
                    f(&t);
                }
            }
            None => {
                FAILED.with(|x| x.borrow_mut().insert(path));
            }
        }
    });
}

/// A fraction's badge: its logo (the white one) on a circle in its colour; the first letter until
/// the logo is there.
pub fn badge(f: &Fraction, size: i32) -> gtk::Widget {
    // (Large text: as high as its letter, else the circle becomes an oval.)
    let size = if crate::ui::widgets::large_text() { size.max(36) } else { size };
    let o = gtk::Overlay::new();
    o.set_size_request(size, size);
    o.set_halign(gtk::Align::Center);
    o.set_valign(gtk::Align::Center);
    o.add_css_class("fraction-badge");
    o.add_css_class(&color_class(&f.color));
    o.set_overflow(gtk::Overflow::Hidden);
    let letter = gtk::Label::builder().label(f.name.get().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()).css_classes(["badge-letter"]).build();
    o.set_child(Some(&letter));
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).build();
    pic.set_size_request(size, size);
    pic.set_visible(false);
    o.add_overlay(&pic);
    let path = if f.logo_reversed.is_empty() { f.logo.clone() } else { f.logo_reversed.clone() };
    let (p, l) = (pic.downgrade(), letter.downgrade());
    with(&path, move |t| {
        if let (Some(p), Some(l)) = (p.upgrade(), l.upgrade()) {
            p.set_paintable(Some(t));
            p.set_visible(true);
            l.set_visible(false);
        }
    });
    o.update_property(&[gtk::accessible::Property::Label(&f.name.get())]);
    o.upcast()
}

/// A picture of the sorting guide (or nothing until it's loaded).
pub fn picture(path: &str, height: i32) -> gtk::Picture {
    let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).height_request(height).visible(false).build();
    let p = pic.downgrade();
    with(path, move |t| {
        if let Some(p) = p.upgrade() {
            p.set_paintable(Some(t));
            p.set_visible(true);
        }
    });
    pic
}

thread_local! {
    static COLOURS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// A CSS class that fills with `hex` (one rule per colour, added the first time it's needed).
pub fn color_class(hex: &str) -> String {
    let hex = crate::model::valid_hex(hex).unwrap_or_else(|| "#8A8F98".into());
    let class = format!("fc-{}", hex[1..].to_lowercase());
    let new = COLOURS.with(|c| c.borrow_mut().insert(hex.clone()));
    if new {
        let css: String = COLOURS.with(|c| {
            c.borrow()
                .iter()
                .map(|h| {
                    let k = h[1..].to_lowercase();
                    format!(".fc-{k} {{ background-color: {h}; }}\n.fc-{k}-text {{ color: {h}; }}\n.fc-{k}-edge {{ border-left: 4px solid {h}; }}\n")
                })
                .collect()
        });
        if let Some(display) = gdk::Display::default() {
            let p = gtk::CssProvider::new();
            p.load_from_string(&css);
            PROVIDER.with(|old| {
                if let Some(o) = old.borrow_mut().take() {
                    gtk::style_context_remove_provider_for_display(&display, &o);
                }
                gtk::style_context_add_provider_for_display(&display, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
                old.replace(Some(p));
            });
        }
    }
    class
}
