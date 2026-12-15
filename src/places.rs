// SPDX-License-Identifier: GPL-3.0-only
//! Finding a postcode by a town's name. The Recycle! API only searches postcodes by number, so the
//! names come from a bundled list of Belgian postcodes and place names (GeoNames, CC BY 4.0, plus
//! the other languages' names of larger towns; made by scripts/make-places.py): "Rumbeke" → 8800.

use std::sync::OnceLock;

/// At most this many postcodes are asked of Recycle! for one name, so a short name doesn't fan out.
pub const MAX_CODES: usize = 8;

const DATA: &str = include_str!("../data/places-be.tsv");

/// What was typed in the postcode step.
#[derive(Debug, PartialEq)]
pub enum Query {
    /// Digits only: "8800", "88".
    Number(String),
    /// A postcode with a name: "8800 Rumbeke", "Rumbeke 8800".
    CodeAndName(String, String),
    /// A name: "Rumbeke", "sint niklaas".
    Name(String),
}

pub fn parse(q: &str) -> Query {
    let q = q.trim();
    if !q.is_empty() && q.chars().all(|c| c.is_ascii_digit()) {
        return Query::Number(q.to_string());
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let is_code = |w: &str| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit());
    if words.len() >= 2 {
        if is_code(words[0]) {
            return Query::CodeAndName(words[0].to_string(), words[1..].join(" "));
        }
        if is_code(words[words.len() - 1]) {
            return Query::CodeAndName(words[words.len() - 1].to_string(), words[..words.len() - 1].join(" "));
        }
    }
    Query::Name(q.to_string())
}

/// Lower case without accents, every run of other characters one space: "Sint-Niklaas" and
/// "sint niklaas" are both "sint niklaas", "Liège" is "liege".
pub fn fold(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut space = true;
    for c in s.chars().flat_map(char::to_lowercase) {
        let rep: &str = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'æ' => "ae",
            'ç' | 'ć' | 'č' => "c",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => "i",
            'ñ' | 'ń' | 'ň' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
            'œ' => "oe",
            'ß' => "ss",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
            'ý' | 'ÿ' => "y",
            'š' | 'ś' => "s",
            'ž' | 'ź' | 'ż' => "z",
            _ if c.is_alphanumeric() => {
                space = false;
                o.push(c);
                continue;
            }
            _ => {
                if !space {
                    o.push(' ');
                    space = true;
                }
                continue;
            }
        };
        space = false;
        o.push_str(rep);
    }
    o.trim_end().to_string()
}

/// How well `name` (folded) matches `q` (folded): 0 the same, 1 starts with it, 2 a word starts with
/// it, 3 has it somewhere; None no match.
pub fn rank(name: &str, q: &str) -> Option<u8> {
    if q.is_empty() {
        return None;
    }
    if name == q {
        Some(0)
    } else if name.starts_with(q) {
        Some(1)
    } else if name.split(' ').any(|w| w.starts_with(q)) || name.contains(&format!(" {q}")) {
        Some(2)
    } else if name.contains(q) {
        Some(3)
    } else {
        None
    }
}

/// A postcode and its place names, each with its folded form.
type Place = (&'static str, Vec<(&'static str, String)>);

/// The list.
fn places() -> &'static Vec<Place> {
    static P: OnceLock<Vec<Place>> = OnceLock::new();
    P.get_or_init(|| {
        DATA.lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (code, names) = l.split_once('\t')?;
                Some((code, names.split('|').filter(|n| !n.is_empty()).map(|n| (n, fold(n))).collect()))
            })
            .collect()
    })
}

/// The postcodes whose place names match `q`, best match first, at most `max`.
pub fn lookup(q: &str, max: usize) -> Vec<String> {
    let q = fold(q);
    let mut hits: Vec<(u8, &str)> = places().iter().filter_map(|(code, names)| names.iter().filter_map(|(_, f)| rank(f, &q)).min().map(|r| (r, *code))).collect();
    hits.sort();
    hits.into_iter().take(max).map(|(_, c)| c.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries() {
        assert_eq!(parse(" 8800 "), Query::Number("8800".into()));
        assert_eq!(parse("88"), Query::Number("88".into()));
        assert_eq!(parse("8800 Rumbeke"), Query::CodeAndName("8800".into(), "Rumbeke".into()));
        assert_eq!(parse("Rumbeke  8800"), Query::CodeAndName("8800".into(), "Rumbeke".into()));
        assert_eq!(parse("Sint Niklaas"), Query::Name("Sint Niklaas".into()));
        assert_eq!(parse("Rumbeke"), Query::Name("Rumbeke".into()));
    }

    #[test]
    fn folding() {
        assert_eq!(fold("Liège"), "liege");
        assert_eq!(fold("Sint-Niklaas"), fold("sint  niklaas"));
        assert_eq!(fold("'s Herenelderen"), "s herenelderen");
        assert_eq!(fold("Lüttich"), "luttich");
        assert_eq!(fold("RUMBEKE"), "rumbeke");
    }

    #[test]
    fn names_to_postcodes() {
        assert_eq!(lookup("Rumbeke", MAX_CODES), vec!["8800"]);
        assert_eq!(lookup("rumbe", MAX_CODES), vec!["8800"]);
        assert_eq!(lookup("Roeselare", MAX_CODES), vec!["8800"]);
        assert_eq!(lookup("Sint-Niklaas", MAX_CODES)[0], "9100");
        assert_eq!(lookup("sint niklaas", MAX_CODES)[0], "9100");
        for q in ["Liège", "liege", "Luik", "Lüttich", "luttich"] {
            assert_eq!(lookup(q, MAX_CODES)[0], "4000", "{q}");
        }
        // Ronse (Renaix in GeoNames) before Ronsele.
        assert_eq!(lookup("Ronse", MAX_CODES), vec!["9600", "9932"]);
        // Aalst the city and Aalst the village of Sint-Truiden.
        let aalst = lookup("Aalst", MAX_CODES);
        assert!(aalst.contains(&"9300".to_string()) && aalst.contains(&"3800".to_string()), "{aalst:?}");
        // A short name: capped.
        assert_eq!(lookup("an", MAX_CODES).len(), MAX_CODES);
        assert!(lookup("Atlantis", MAX_CODES).is_empty());
        assert!(lookup("", MAX_CODES).is_empty());
    }
}
