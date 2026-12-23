// SPDX-License-Identifier: GPL-3.0-only
//! Fractions that share a name (Guide.kt: entries, apartNames, choices). Recycle!'s translations can
//! drop the difference ("Grofvuil" and "Grofvuil op aanvraag" are both "Bulky waste"): each then says
//! what sets it apart.

use std::collections::HashSet;

use crate::model::{Fraction, GuideFraction, GuideNode};
use crate::ui::guide::{fold, leaves, node_title, plain};

/// The places in `list` that share a (folded) name, by first appearance.
fn same_names<'a>(names: impl Iterator<Item = &'a Fraction>) -> Vec<Vec<usize>> {
    let mut groups: Vec<(String, Vec<usize>)> = vec![];
    for (i, f) in names.enumerate() {
        let key = fold(f.name.get().trim());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    groups.into_iter().map(|(_, g)| g).collect()
}

/// What tells fractions with the same name apart by their names alone, or None when nothing does: the
/// logo's name often keeps the difference, else the name in another language. None in the list: that
/// one has nothing to add.
pub fn apart_names(list: &[&Fraction]) -> Option<Vec<Option<String>>> {
    let pick = |text: &dyn Fn(&Fraction) -> String| -> Option<Vec<Option<String>>> {
        let all: Vec<String> = list.iter().map(|f| text(f)).collect();
        let different: HashSet<String> = all.iter().map(|s| fold(s)).collect();
        if all.iter().any(|s| s.is_empty()) || different.len() != list.len() {
            return None;
        }
        Some(all.into_iter().zip(list).map(|(s, f)| Some(s).filter(|s| fold(s) != fold(&f.name.get()))).collect())
    };
    pick(&|f| f.logo_name.get()).or_else(|| ["nl", "fr", "de", "en"].iter().find_map(|l| pick(&|f| f.name.get_in(l))))
}

/// The guide's fractions to show: their place in the guide and what sets them apart. Different names
/// (also in another language) are different collections and all stay. With nothing but the same name,
/// the same rules show once, one without rules goes when another has them, and other rules set apart.
pub fn entries(guide: &[GuideFraction]) -> Vec<(usize, Option<String>)> {
    let mut out: Vec<(usize, Option<String>)> = vec![];
    for same in same_names(guide.iter().map(|g| &g.fraction)) {
        if same.len() == 1 {
            out.push((same[0], None));
            continue;
        }
        if let Some(names) = apart_names(&same.iter().map(|i| &guide[*i].fraction).collect::<Vec<_>>()) {
            out.extend(same.into_iter().zip(names));
            continue;
        }
        let with_rules: Vec<usize> = same.iter().copied().filter(|i| has_rules(&guide[*i])).collect();
        let mut seen = HashSet::new();
        let kept: Vec<usize> = if with_rules.is_empty() { same } else { with_rules }.into_iter().filter(|i| seen.insert(rules(&guide[*i].nodes))).collect();
        if let [only] = kept[..] {
            out.push((only, None));
            continue;
        }
        if let Some(names) = apart_names(&kept.iter().map(|i| &guide[*i].fraction).collect::<Vec<_>>()) {
            out.extend(kept.into_iter().zip(names));
            continue;
        }
        let texts: Vec<Vec<String>> = kept.iter().map(|i| lines(&guide[*i])).collect();
        let found: Vec<(usize, Option<String>)> = kept.iter().enumerate().map(|(k, i)| (*i, texts[k].iter().find(|l| !texts.iter().enumerate().any(|(j, t)| j != k && t.contains(l))).cloned())).collect();
        if found.iter().any(|(_, a)| a.is_some()) {
            out.extend(found);
        } else {
            out.extend(found.into_iter().take(1));
        }
    }
    out.sort_by_key(|(i, _)| *i);
    out
}

/// One switch or legend entry: a fraction, the ids it stands for and, for a double name, what sets it apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub ids: Vec<String>,
    pub fraction: Fraction,
    pub apart: Option<String>,
}

/// `fractions` as choices. Those with the same name say what sets them apart: their names, else the
/// addresses they're collected at (`places`, by id); when neither does, one choice stands for them all.
pub fn choices(fractions: &[Fraction], places: impl Fn(&str) -> String) -> Vec<Choice> {
    let mut out = vec![];
    for same in same_names(fractions.iter()) {
        let list: Vec<&Fraction> = same.iter().map(|i| &fractions[*i]).collect();
        let one = |apart| Choice { ids: list.iter().map(|f| f.id.clone()).collect(), fraction: list[0].clone(), apart };
        if list.len() == 1 {
            out.push(one(None));
            continue;
        }
        let at: Vec<String> = list.iter().map(|f| places(&f.id)).collect();
        let by_place = || (at.iter().all(|p| !p.is_empty()) && at.iter().collect::<HashSet<_>>().len() == at.len()).then(|| at.iter().cloned().map(Some).collect::<Vec<_>>());
        match apart_names(&list).or_else(by_place) {
            Some(apart) => out.extend(list.iter().zip(apart).map(|(f, apart)| Choice { ids: vec![f.id.clone()], fraction: (*f).clone(), apart })),
            None => out.push(one(None)),
        }
    }
    out
}

fn paths(nodes: &[GuideNode]) -> Vec<Vec<&GuideNode>> {
    let mut out = vec![];
    leaves(nodes, &mut vec![], &mut out);
    out
}

fn has_rules(g: &GuideFraction) -> bool {
    paths(&g.nodes).iter().any(|p| p.last().is_some_and(|n| n.has_rules()))
}

/// What the entries say, without the pictures.
fn rules(nodes: &[GuideNode]) -> Vec<Vec<String>> {
    paths(nodes)
        .iter()
        .filter_map(|p| {
            let n = p.last()?;
            let mut v: Vec<String> = p.iter().map(|n| node_title(n)).collect();
            v.extend([&n.includes, &n.excludes, &n.information].map(|t| plain(&t.get())));
            Some(v)
        })
        .collect()
}

/// The lines that may tell a fraction from another with its name: its entries' names first, then their rules.
fn lines(g: &GuideFraction) -> Vec<String> {
    let name = g.fraction.name.get();
    let all = paths(&g.nodes);
    let titles = all.iter().flatten().flat_map(|n| [n.title.get(), n.subtitle.get()]);
    let texts = all.iter().filter_map(|p| p.last()).flat_map(|n| [&n.information, &n.includes, &n.excludes]).flat_map(|t| plain(&t.get()).lines().map(str::to_string).collect::<Vec<_>>());
    titles.chain(texts).map(|l| l.trim().trim_start_matches("• ").to_string()).filter(|l| !l.is_empty() && *l != name && l != "/" && l != "-").collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Names;

    fn names(l: &[(&str, &str)]) -> Names {
        Names(l.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }
    fn fr(id: &str, name: Names, logo: &str) -> Fraction {
        Fraction { id: id.into(), name, logo_name: if logo.is_empty() { Names::default() } else { names(&[("nl", logo)]) }, ..Default::default() }
    }
    fn big(id: &str, name: Names, inc: &str, exc: &str, logo: &str) -> GuideFraction {
        let node = GuideNode { title: names(&[("nl", "Grofvuil")]), includes: names(&[("nl", inc)]), excludes: names(&[("nl", exc)]), ..Default::default() };
        GuideFraction { fraction: fr(id, name, logo), nodes: vec![node] }
    }
    fn apart(g: &[GuideFraction]) -> Vec<(usize, Option<String>)> {
        entries(g)
    }
    fn some(i: usize, s: &str) -> (usize, Option<String>) {
        (i, Some(s.into()))
    }

    /// Two kinds whose translated names are the same: both stay, also with the same rules.
    #[test]
    fn a_name_the_translation_made_the_same() {
        // The same in every language the app can pick first (nl), different in French.
        let two = |rules: &str| vec![big("a", names(&[("nl", "Bulky waste"), ("fr", "Encombrants")]), "Zetels", "", ""), big("b", names(&[("nl", "Bulky waste"), ("fr", "Encombrants sur demande")]), rules, "", "")];
        if crate::i18n::language() != "fr" {
            assert_eq!(apart(&two("Kasten")), [some(0, "Encombrants"), some(1, "Encombrants sur demande")]);
            assert_eq!(apart(&two("Zetels")), [some(0, "Encombrants"), some(1, "Encombrants sur demande")]);
        }
        // The logo's name goes first, and one that only repeats the name adds nothing.
        let n = || names(&[("nl", "Bulky waste")]);
        assert_eq!(apart(&[big("a", n(), "Zetels", "", "Bulky waste"), big("b", n(), "Kasten", "", "Bulky waste (request)")]), [(0, None), some(1, "Bulky waste (request)")]);
    }

    #[test]
    fn doubles_never_look_the_same() {
        let n = || names(&[("nl", "Grofvuil")]);
        // Really the same: once.
        assert_eq!(apart(&[big("a", n(), "Zetels", "", ""), big("p", names(&[("nl", "PMD")]), "Blik", "", ""), big("b", n(), "Zetels", "", "")]), [(0, None), (1, None)]);
        // Only what doesn't go in differs: that line tells them apart.
        assert_eq!(apart(&[big("a", n(), "Zetels", "Matrassen", ""), big("b", n(), "Zetels", "Banden", "")]), [some(0, "Matrassen"), some(1, "Banden")]);
        // Without any rules next to one that has them, and with a difference nobody can see: once.
        let empty = GuideFraction { fraction: fr("e", n(), ""), nodes: vec![] };
        assert_eq!(apart(&[empty, big("b", n(), "Zetels", "", "")]), [(1, None)]);
        assert_eq!(apart(&[big("a", n(), "Zetels\nKasten", "", ""), big("b", n(), "Kasten\nZetels", "", "")]).len(), 1);
    }

    #[test]
    fn reminders_about_doubles() {
        let place = |id: &str| if id == "b" { "Work" } else { "Home" }.to_string();
        let f = |id: &str, nl: &str, logo: &str| fr(id, names(&[("nl", nl)]), logo);
        let of = |l: &[Fraction]| choices(l, place).into_iter().map(|c| (c.ids.join("+"), c.apart)).collect::<Vec<_>>();
        let is = |id: &str, a: &str| (id.to_string(), Some(a.to_string()).filter(|s| !s.is_empty()));
        assert_eq!(of(&[f("a", "Restafval", "Zak"), f("b", "Restafval", "Bak"), f("c", "PMD", "")]), [is("a", "Zak"), is("b", "Bak"), is("c", "")]);
        assert_eq!(of(&[f("a", "Restafval", ""), f("b", "Restafval", "")]), [is("a", "Home"), is("b", "Work")]);
        assert_eq!(of(&[f("c", "Grofvuil", ""), f("d", "Grofvuil", "")]), [is("c+d", "")]);
    }
}
