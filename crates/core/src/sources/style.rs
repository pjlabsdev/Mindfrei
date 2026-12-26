//! Zitierweisen: Verweis im Text und Eintrag im Literaturverzeichnis.

use super::{Cite, Library, Source};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Apa,
    Harvard,
    Chicago,
    Mla,
    Ieee,
}

/// Zitierweisen mit Kennung und Name.
pub const STYLES: [(Style, &str, &str); 5] =
    [(Style::Apa, "apa", "APA (7. Auflage)"), (Style::Harvard, "harvard", "Harvard"), (Style::Chicago, "chicago", "Chicago (Autor und Jahr)"), (Style::Mla, "mla", "MLA (9. Auflage)"), (Style::Ieee, "ieee", "IEEE")];

/// Setzt Verweise und Einträge für eine Datei.
pub(super) struct Writer<'a> {
    lib: &'a Library,
    /// zitierte Schlüssel in der Reihenfolge ihres ersten Auftretens
    order: &'a [String],
    /// a, b, c … hinter dem Jahr, wo Verfasser und Jahr sonst gleich wären
    letters: std::collections::HashMap<&'a str, char>,
}

fn family(n: &str) -> &str {
    n.split(',').next().unwrap_or(n).trim()
}

/// Vornamen als Anfangsbuchstaben: „Hans-Peter Maria“ → „H.-P. M.“
fn initials(n: &str) -> String {
    let given = n.split_once(',').map_or("", |x| x.1);
    let short = |w: &str| w.split('-').filter_map(|p| p.chars().next()).map(|c| format!("{}.", c.to_uppercase())).collect::<Vec<_>>().join("-");
    given.split_whitespace().map(short).collect::<Vec<_>>().join(" ")
}

fn given(n: &str) -> &str {
    n.split_once(',').map_or("", |x| x.1.trim())
}

/// Hängt an, was es gibt: „a, b, c“.
fn joined(parts: &[String], sep: &str) -> String {
    parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(sep)
}

fn with(pre: &str, t: &str, post: &str) -> String {
    if t.is_empty() { String::new() } else { format!("{pre}{t}{post}") }
}

/// Satz mit genau einem Punkt am Ende.
fn ended(t: &str) -> String {
    let t = t.trim();
    if t.is_empty() || t.ends_with(['.', '?', '!']) { t.to_string() } else { format!("{t}.") }
}

impl Source {
    fn people(&self) -> &[String] {
        if self.authors.is_empty() { &self.editors } else { &self.authors }
    }

    fn address(&self) -> String {
        if self.doi.is_empty() { self.url.clone() } else { format!("https://doi.org/{}", self.doi) }
    }

    fn date(&self) -> &str {
        if self.year.is_empty() { "o. J." } else { &self.year }
    }

    fn range(&self) -> String {
        self.pages.replace('-', "–").replace("––", "–")
    }
}

impl<'a> Writer<'a> {
    pub(super) fn new(lib: &'a Library, order: &'a [String]) -> Self {
        let mut letters = std::collections::HashMap::new();
        if matches!(lib.style, Style::Apa | Style::Harvard | Style::Chicago) {
            let name = |s: &Source| (s.people().iter().map(|p| family(p).to_lowercase()).collect::<Vec<_>>(), s.year.clone());
            let mut groups: std::collections::BTreeMap<_, Vec<&Source>> = Default::default();
            for s in lib.list.iter().filter(|s| order.contains(&s.key) && !s.people().is_empty() && !s.year.is_empty()) {
                groups.entry(name(s)).or_default().push(s);
            }
            for mut g in groups.into_values().filter(|g| g.len() > 1) {
                g.sort_by(|a, b| crate::sorting::compare(&a.title, &b.title));
                letters.extend(g.into_iter().zip('a'..='z').map(|(s, c)| (s.key.as_str(), c)));
            }
        }
        Writer { lib, order, letters }
    }

    fn year(&self, s: &Source) -> String {
        format!("{}{}", s.date(), self.letters.get(s.key.as_str()).map(char::to_string).unwrap_or_default())
    }

    fn number(&self, key: &str) -> usize {
        self.order.iter().position(|k| k == key).map_or(0, |i| i + 1)
    }

    /// Namen im Verweis: einer, zwei oder „et al.“; ohne Verfasser der Titel.
    fn short(&self, s: &Source) -> String {
        let p = s.people();
        let and = if self.lib.style == Style::Apa { "&" } else { "und" };
        match p {
            [] => {
                let t: Vec<&str> = s.title.split_whitespace().collect();
                let cut = if t.len() > 5 { format!("{} …", t[..5].join(" ")) } else { t.join(" ") };
                format!("„{cut}“")
            }
            [a] => family(a).to_string(),
            [a, b] => format!("{} {and} {}", family(a), family(b)),
            [a, b, c] if self.lib.style == Style::Chicago => format!("{}, {} {and} {}", family(a), family(b), family(c)),
            [a, ..] => format!("{} et al.", family(a)),
        }
    }

    /// Verweis eines Punkts; Schlüssel ohne Quelle fehlen.
    pub(super) fn cite(&self, cites: &[Cite]) -> String {
        let known: Vec<(&Cite, &Source)> = cites.iter().filter_map(|c| self.lib.get(&c.key).map(|s| (c, s))).collect();
        if known.is_empty() {
            return String::new();
        }
        if self.lib.style == Style::Ieee {
            return known.iter().map(|(c, _)| format!("[{}{}]", self.number(&c.key), with(", ", &c.at, ""))).collect::<Vec<_>>().join(", ");
        }
        let one = |(c, s): &(&Cite, &Source)| {
            let who = self.short(s);
            // Chicago und MLA nennen nur die Zahl der Seite
            let bare = c.at.trim_start_matches(|x: char| !x.is_ascii_digit());
            let bare = if bare.is_empty() { &c.at } else { bare };
            match self.lib.style {
                Style::Apa => format!("{who}, {}{}", self.year(s), with(", ", &c.at, "")),
                Style::Chicago => format!("{who} {}{}", self.year(s), with(", ", bare, "")),
                Style::Mla => format!("{who}{}", with(" ", bare, "")),
                _ => format!("{who} {}{}", self.year(s), with(", ", &c.at, "")),
            }
        };
        format!("({})", known.iter().map(one).collect::<Vec<_>>().join("; "))
    }

    /// Das Verzeichnis: nach Namen geordnet, bei IEEE in der Reihenfolge der Verweise.
    pub(super) fn list(&self, all: bool) -> Vec<(String, String)> {
        let mut v: Vec<&Source> = self.lib.list.iter().filter(|s| all || self.order.contains(&s.key)).collect();
        if self.lib.style == Style::Ieee {
            v.sort_by_key(|s| match self.number(&s.key) {
                0 => usize::MAX,
                n => n,
            });
        } else {
            let key = |s: &Source| format!("{} {} {}", s.people().join(" "), if s.people().is_empty() { "" } else { &s.year }, s.title);
            v.sort_by(|a, b| crate::sorting::compare(&key(a), &key(b)));
        }
        let entry = |(i, s): (usize, &&Source)| {
            let t = match self.lib.style {
                Style::Apa | Style::Harvard => self.author_year(s),
                Style::Chicago => self.chicago(s),
                Style::Mla => self.mla(s),
                Style::Ieee => format!("[{}] {}", i + 1, self.ieee(s)),
            };
            (s.key.clone(), t.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        v.iter().enumerate().map(entry).collect()
    }

    /// „Müller, H., & Maier, E.“
    fn inverted(&self, list: &[String]) -> String {
        let one = |n: &String| joined(&[family(n).to_string(), initials(n)], ", ");
        let and = if self.lib.style == Style::Apa { ", & " } else { " und " };
        match list {
            [] => String::new(),
            [a] => one(a),
            // APA nennt bis zu 20 Namen, dann drei Punkte und den letzten
            l if l.len() > 20 => format!("{}, … {}", l[..19].iter().map(one).collect::<Vec<_>>().join(", "), one(&l[l.len() - 1])),
            [front @ .., last] => format!("{}{and}{}", front.iter().map(one).collect::<Vec<_>>().join(", "), one(last)),
        }
    }

    fn author_year(&self, s: &Source) -> String {
        let eds = s.authors.is_empty() && !s.editors.is_empty();
        let who = format!("{}{}", self.inverted(s.people()), if eds { " (Hrsg.)" } else { "" });
        let year = format!("({})", self.year(s));
        let head = if who.is_empty() { format!("{} {year}.", s.title) } else { format!("{who} {year}. {}", s.title) };
        let mut head = head.trim().to_string();
        let edition = with("", &s.edition, if s.edition.chars().all(|c| c.is_ascii_digit()) { ". Aufl." } else { "" });
        if !edition.is_empty() && s.kind != "chapter" {
            head = format!("{head} ({edition})");
        }
        let issue = format!("{}{}", s.volume, with("(", &s.issue, ")"));
        let house = joined(&[if self.lib.style == Style::Harvard { s.place.clone() } else { String::new() }, s.publisher.clone()], ": ");
        let body = match s.kind.as_str() {
            "article" => joined(&[s.container.clone(), issue, s.range()], ", "),
            "chapter" | "conference" => {
                let eds = if eds { String::new() } else { with("", &s.editors.iter().map(|e| format!("{} {}", initials(e), family(e)).trim().to_string()).collect::<Vec<_>>().join(", "), " (Hrsg.)") };
                let inside = with("In ", &joined(&[eds, s.container.clone()], ", "), "");
                joined(&[format!("{inside}{}", with(" (S. ", &s.range(), ")")), house], ". ")
            }
            _ => joined(&[s.container.clone(), house], ". "),
        };
        let seen = if s.kind == "web" { with("Abgerufen am ", &day(&s.accessed), "") } else { String::new() };
        let address = joined(&[seen, s.address()], if s.kind == "web" { ", von " } else { " " });
        joined(&[ended(&head), ended(&body), address], " ")
    }

    fn chicago(&self, s: &Source) -> String {
        let list = s.people();
        let who = match list {
            [] => String::new(),
            [a, rest @ ..] => {
                let others: Vec<String> = rest.iter().map(|n| format!("{} {}", given(n), family(n)).trim().to_string()).collect();
                match others.as_slice() {
                    [] => a.clone(),
                    [b] => format!("{a} und {b}"),
                    [front @ .., last] => format!("{a}, {} und {last}", front.join(", ")),
                }
            }
        };
        let eds = if s.authors.is_empty() && !list.is_empty() { ", Hrsg." } else { "" };
        let quoted = matches!(s.kind.as_str(), "article" | "chapter" | "conference" | "web");
        let title = if quoted { format!("„{}“", ended(&s.title)) } else { ended(&s.title) };
        let body = match s.kind.as_str() {
            "article" => format!("{} {}{}{}", s.container, s.volume, with(" (", &s.issue, ")"), with(": ", &s.range(), "")),
            "chapter" | "conference" => joined(&[with("In ", &s.container, ""), s.range()], ", "),
            _ => s.container.clone(),
        };
        let house = joined(&[s.place.clone(), s.publisher.clone()], ": ");
        joined(&[ended(&format!("{who}{eds}")), format!("{}.", self.year(s).trim_end_matches('.')), title, ended(&body), ended(&house), ended(&s.address())], " ")
    }

    fn mla(&self, s: &Source) -> String {
        let who = match s.people() {
            [] => String::new(),
            [a] => a.clone(),
            [a, b] => format!("{a}, und {} {}", given(b), family(b)),
            [a, ..] => format!("{a}, et al."),
        };
        let quoted = matches!(s.kind.as_str(), "article" | "chapter" | "conference" | "web");
        let title = if quoted { format!("„{}“", ended(&s.title)) } else { ended(&s.title) };
        let rest = [s.container.clone(), with("Bd. ", &s.volume, ""), with("Nr. ", &s.issue, ""), s.publisher.clone(), s.year.clone(), with("S. ", &s.range(), ""), s.address()];
        joined(&[ended(&who), title, ended(&joined(&rest, ", "))], " ")
    }

    fn ieee(&self, s: &Source) -> String {
        let one = |n: &String| format!("{} {}", initials(n), family(n)).trim().to_string();
        let who = match s.people() {
            [] => String::new(),
            l if l.len() > 6 => format!("{} et al.", one(&l[0])),
            [a] => one(a),
            [front @ .., last] => format!("{} und {}", front.iter().map(one).collect::<Vec<_>>().join(", "), one(last)),
        };
        let quoted = matches!(s.kind.as_str(), "article" | "chapter" | "conference" | "web");
        let title = if quoted { format!("„{}“", s.title) } else { s.title.clone() };
        let inside = if matches!(s.kind.as_str(), "chapter" | "conference") { with("in ", &s.container, "") } else { s.container.clone() };
        let house = joined(&[s.place.clone(), s.publisher.clone()], ": ");
        let parts = [who, title, inside, with("Bd. ", &s.volume, ""), with("Nr. ", &s.issue, ""), house, s.year.clone(), with("S. ", &s.range(), ""), with("doi: ", &s.doi, "")];
        let url = if s.doi.is_empty() { with("[Online]. Verfügbar: ", &s.url, "") } else { String::new() };
        joined(&[ended(&joined(&parts, ", ")), url], " ")
    }
}

/// „26.12.2026“ aus „2026-12-26“.
fn day(iso: &str) -> String {
    match iso.split('-').collect::<Vec<_>>().as_slice() {
        [y, m, d] => format!("{d}.{m}.{y}"),
        _ => iso.to_string(),
    }
}
