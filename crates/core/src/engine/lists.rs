//! Listen aus Textverarbeitungen: Die Zwischenablage bringt sie als HTML mit den Ebenen, sonst als Text,
//! in dem Aufzählungszeichen und Nummern stehen, aber keine Einrückung.

use crate::model::{Map, NodeId};
pub(crate) use look::{add as add_look, Look};

mod borders;
pub(super) mod cells;
mod look;

/// Tiefere Ebenen gibt es in keiner Textverarbeitung, nur in kaputten Dateien.
const DEEPEST: usize = 100;
/// Größe des Grundtexts in Punkt, wenn nichts anderes bekannt ist
pub(super) const BASE_PT: f32 = 12.0;

/// Eine Zeile der Gliederung; was weiter eingerückt ist als die Zeile darüber, gehört unter sie.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Line {
    pub indent: usize,
    pub text: String,
    pub link: Option<String>,
    /// Kästchen davor: abgehakt oder offen
    pub done: Option<bool>,
    /// Aussehen, das für die ganze Zeile gilt
    pub look: Option<Look>,
}

/// Teilbäume aus eingerückten Zeilen.
pub(super) fn grow(lines: impl IntoIterator<Item = Line>) -> Vec<Map> {
    grow_from(lines, BASE_PT)
}

/// `base`: Größe des Grundtexts in Punkt.
fn grow_from(lines: impl IntoIterator<Item = Line>, base: f32) -> Vec<Map> {
    let mut roots: Vec<Map> = Vec::new();
    // Stapel: (Einrückung, Knoten im letzten Baum)
    let mut stack: Vec<(usize, NodeId)> = Vec::new();
    for l in lines {
        while stack.last().is_some_and(|&(i, _)| i >= l.indent) {
            stack.pop();
        }
        let id = match (stack.last(), roots.last_mut()) {
            (Some(&(_, parent)), Some(m)) => m.add_child(parent, &l.text),
            _ => {
                roots.push(Map::new(&l.text));
                0
            }
        };
        stack.push((l.indent, id));
        if let Some(m) = roots.last_mut() {
            m.nodes[id].link = l.link;
            if let Some(look) = l.look {
                look.apply(&mut m.nodes[id], base);
            }
            if let Some(d) = l.done {
                m.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(if d { "100" } else { "0" }));
            }
        }
    }
    roots
}

/// Kästchen am Anfang eines Punkts („[x] “, „☐ “): ob es abgehakt ist, und der Text dahinter.
pub(super) fn checkbox(t: &str) -> Option<(bool, &str)> {
    [("[ ] ", false), ("[x] ", true), ("[X] ", true), ("☐ ", false), ("☑ ", true), ("☒ ", true)].iter().find_map(|(p, d)| t.strip_prefix(p).map(|r| (*d, r)))
}

/// Art eines Aufzählungszeichens; gleiche Art heißt gleiche Ebene.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Bullet(char),
    /// „1.“, „1)“
    Number(char),
    /// „1.1“, „1.1.“: Zahl der Teile
    Path(usize),
    /// „a)“, „A.“: Großbuchstabe, Zeichen dahinter
    Letter(bool, char),
    /// „iv.“, „IV)“
    Roman(bool, char),
}

/// Zeichen, die Word, LibreOffice und Browser vor Listenpunkte setzen, auch aus Symbolschriften.
fn is_bullet(c: char) -> bool {
    matches!(c, '•' | '·' | 'o' | '§' | '▪' | '▫' | '■' | '□' | '●' | '○' | '◦' | '‣' | '⁃' | '◆' | '◇' | '➢' | '➔' | '✓' | '✔' | '–' | '-' | '*' | 'Ø' | 'ü' | 'v' | 'q' | '\u{f000}'..='\u{f0ff}')
}

/// Zerlegt „•⇥Text“ in Zeichen und Text. `before`: der Buchstabe des vorigen Punkts, damit „i.“ nach
/// „h.“ ein Buchstabe ist und keine römische Eins.
fn marked(line: &str, before: Option<char>) -> Option<(Mark, &str)> {
    let (mark, text) = line.trim_start().split_once('\t')?;
    let mark = mark.trim_end();
    let mut c = mark.chars();
    let (first, end) = (c.next()?, mark.chars().next_back()?);
    let kind = if c.next().is_none() {
        is_bullet(first).then_some(Mark::Bullet(first))?
    } else {
        let closed = matches!(end, '.' | ')');
        let body = mark.trim_start_matches('(').trim_end_matches(['.', ')']);
        let parts: Vec<&str> = body.split('.').collect();
        let upper = body.chars().all(char::is_uppercase);
        let letter = body.chars().next().filter(|c| c.is_ascii_alphabetic() && body.len() == 1);
        let next = letter.is_some_and(|l| before.is_some_and(|b| b as u32 + 1 == l as u32));
        if parts.len() > 1 && parts.iter().all(|p| !p.is_empty() && p.len() < 4 && p.bytes().all(|b| b.is_ascii_digit())) {
            Mark::Path(parts.len())
        } else if !closed {
            return None;
        } else if !body.is_empty() && body.len() < 5 && body.bytes().all(|b| b.is_ascii_digit()) {
            Mark::Number(end)
        } else if !body.is_empty() && body.len() < 9 && !next && (upper || body == body.to_lowercase()) && body.chars().all(|c| "ivxIVX".contains(c)) {
            Mark::Roman(upper, end)
        } else if letter.is_some() {
            Mark::Letter(upper, end)
        } else {
            return None;
        }
    };
    Some((kind, text.trim()))
}

/// Liste, die als Text mit Aufzählungszeichen und Tabulator ankam („•⇥Eins“, „o⇥Zwei“): die Zeilen mit
/// ihrer Ebene. Jede neue Art von Zeichen ist eine Ebene tiefer, eine bekannte führt dorthin zurück.
/// `None`, wenn es keine solche Liste ist.
pub(super) fn from_text(text: &str) -> Option<Vec<Line>> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut letter = None;
    let marks: Vec<Option<(Mark, &str)>> = lines
        .iter()
        .map(|l| {
            let m = marked(l, letter);
            if let Some((Mark::Letter(..), _)) = m {
                letter = l.trim_start_matches(|c: char| !c.is_alphabetic()).chars().next();
            }
            m
        })
        .collect();
    // „1.5⇥2.5“ sind Zahlen in Zellen: Nummern wie „1.1“ gehören zu einer Liste, die mit „1“ beginnt
    let first = marks.iter().flatten().next()?.0;
    // und ein Buchstabe allein ist nur unter einem anderen Zeichen eine Aufzählung
    let cells = matches!(first, Mark::Path(_)) || matches!(first, Mark::Bullet(c) if c.is_alphabetic());
    if cells || lines.iter().any(|l| l.trim().matches('\t').count() > 1) {
        return None;
    }
    // manche Programme rücken die Zeilen zusätzlich ein, dann gilt das
    let deep = |l: &str| l.replace('\t', "    ").len() - l.replace('\t', "    ").trim_start().len();
    let indented = lines.iter().any(|l| deep(l) > 0);
    let mut open: Vec<Mark> = Vec::new();
    let mut out = Vec::new();
    for (l, m) in lines.iter().zip(marks) {
        let Some((mark, text)) = m else {
            open.clear();
            out.push(Line { indent: if indented { deep(l) } else { 0 }, text: l.trim().into(), link: None, done: None, look: None });
            continue;
        };
        let level = match (mark, open.iter().position(|o| *o == mark)) {
            (Mark::Path(n), _) => {
                open.resize(n - 1, Mark::Number('.'));
                n - 1
            }
            (_, Some(at)) => at,
            _ => open.len(),
        };
        open.truncate(level);
        open.push(mark);
        out.push(Line { indent: if indented { deep(l) } else { level.min(DEEPEST) }, text: text.into(), link: None, done: None, look: None });
    }
    out.retain(|l| !l.text.is_empty());
    (!out.is_empty()).then_some(out)
}

/// So weit ist eingerückt, was unter einer Überschrift steht; dazwischen passen alle Ebenen einer Liste.
const STEP: usize = 1000;

/// Liest Listen, Überschriften und Absätze aus dem HTML der Zwischenablage (Word, LibreOffice, Google
/// Docs, Browser). `None`, wenn darin keine Liste und keine Überschrift steht oder wenn es eine Tabelle ist.
pub(super) fn from_html(html: &str) -> Option<Vec<Line>> {
    read(html).filter(|r| r.ordered && !r.out.is_empty()).map(|r| r.out)
}

/// Teilbäume aus fremdem Text: Ebenen aus dem HTML, wenn es Listen oder Überschriften hat, und mit
/// `format` das Aussehen der Zeilen.
pub(super) fn grow_html(text: &str, html: &str, format: bool) -> Vec<Map> {
    let Some(mut r) = read(html) else { return super::clip::parse_outline(text) };
    let base = look::base(&mut r.out, html);
    if !format {
        r.out.iter_mut().for_each(|l| l.look = None);
    }
    if r.ordered && !r.out.is_empty() {
        return grow_from(r.out, base);
    }
    let mut subs = super::clip::parse_outline(text);
    // nur Absätze: Ebenen und Wortlaut kommen aus dem Text, das Aussehen aus dem HTML
    let same = |a: &str, b: &str| a.split_whitespace().eq(b.split_whitespace());
    if subs.len() == r.out.len() && subs.iter().zip(&r.out).all(|(m, l)| m.count() == 1 && same(&m.nodes[m.root].text, &l.text)) {
        for (m, look) in subs.iter_mut().zip(r.out).filter_map(|(m, l)| Some((m, l.look?))) {
            let root = m.root;
            look.apply(&mut m.nodes[root], base);
        }
    }
    subs
}

/// Liest alle Zeilen; `None` bei einer Tabelle.
fn read(html: &str) -> Option<Reader> {
    let mut r = Reader::default();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        r.text(&rest[..at]);
        rest = &rest[at..];
        // Word setzt das gezeichnete Aufzählungszeichen zwischen zwei Bedingungen
        if let Some(open) = ["<![if !supportLists]>", "<!--[if !supportLists]-->"].iter().find(|o| starts(rest, o)) {
            let shut = ["<![endif]>", "<!--[endif]-->"].iter().filter_map(|c| rest.find(c).map(|i| i + c.len())).min();
            rest = &rest[shut.unwrap_or(open.len())..];
        } else if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->").map_or(rest.len(), |i| i + 3)..];
        } else {
            let (tag, after) = split_tag(rest);
            rest = after;
            let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
            if matches!(name.as_str(), "table" | "td") {
                return None;
            }
            if matches!(name.as_str(), "style" | "script" | "title" | "xml") && !tag.starts_with('/') {
                let shut = format!("</{name}");
                let at = rest.as_bytes().windows(shut.len()).position(|w| w.eq_ignore_ascii_case(shut.as_bytes()));
                rest = &rest[at.unwrap_or(rest.len())..];
            } else {
                r.tag(&name, tag);
            }
        }
    }
    r.text(rest);
    r.flush();
    Some(r)
}

/// Ob Text aus einem anderen Programm eine Liste ist und keine Tabelle: „1.⇥Eins“ sieht wie zwei Zellen
/// aus. `html`: derselbe Inhalt als HTML, falls die Zwischenablage ihn hat.
pub fn is_list(text: &str, html: Option<&str>) -> bool {
    match html {
        Some(h) if from_html(h).is_some() => true,
        Some(h) if h.to_ascii_lowercase().contains("<table") => false,
        _ => from_text(text).is_some() && text.lines().filter(|l| !l.trim().is_empty()).all(|l| marked(l, None).is_some()),
    }
}

fn starts(t: &str, with: &str) -> bool {
    t.get(..with.len()).is_some_and(|h| h.eq_ignore_ascii_case(with))
}

/// Marke am Anfang von `t` ohne ihre Klammern und was danach kommt.
fn split_tag(t: &str) -> (&str, &str) {
    let (tag, rest) = t.split_at(tag_end(t));
    (tag.strip_prefix('<').unwrap_or(tag).trim_end_matches('>'), rest)
}

/// Länge der Marke am Anfang von `t`; ein `>` in Anführungszeichen beendet sie nicht.
fn tag_end(t: &str) -> usize {
    let mut quote = None;
    for (i, c) in t.char_indices() {
        match (quote, c) {
            (None, '>') => return i + 1,
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    t.len()
}

/// Wert einer Angabe wie `style="…"`; Word lässt die Anführungszeichen manchmal weg.
fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let b = tag.as_bytes();
    // „align“ steckt auch in „valign“
    let starts = |at: usize| at == 0 || matches!(b[at - 1], b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b'/');
    let at = b.windows(name.len() + 1).enumerate().position(|(i, w)| w[..name.len()].eq_ignore_ascii_case(name.as_bytes()) && w[name.len()] == b'=' && starts(i))?;
    let v = &tag[at + name.len() + 1..];
    match v.chars().next()? {
        q @ ('"' | '\'') => v[1..].split(q).next(),
        _ => v.split_whitespace().next(),
    }
}

#[derive(Default)]
struct Reader {
    out: Vec<Line>,
    now: Line,
    /// offene Listen
    depth: usize,
    /// offene Listenpunkte
    items: usize,
    /// Stufen der Überschriften, unter denen der Text steht
    headings: Vec<usize>,
    /// Es gab eine Liste oder Überschrift
    ordered: bool,
    open: look::Open,
}

impl Reader {
    fn base(&self) -> usize {
        self.headings.len() * STEP
    }

    fn text(&mut self, t: &str) {
        let before = self.now.text.len();
        for c in crate::more::decode_entities(t).chars() {
            // Umbrüche im Quelltext sind Leerzeichen, geschützte bleiben
            if matches!(c, ' ' | '\n' | '\r' | '\t') {
                if !self.now.text.is_empty() && !self.now.text.ends_with([' ', '\n']) {
                    self.now.text.push(' ');
                }
            } else if !c.is_control() && !matches!(c, '\u{feff}' | '\u{200b}') {
                // LibreOffice beendet den Inhalt mit einem Nullzeichen
                self.now.text.push(c);
            }
        }
        if !self.now.text.get(before..).unwrap_or_default().trim().is_empty() {
            look::add(&mut self.now.look, self.open.now());
        }
    }

    fn flush(&mut self) {
        let mut l = std::mem::take(&mut self.now);
        l.text = l.text.trim().lines().map(str::trim).collect::<Vec<_>>().join("\n");
        if !l.text.is_empty() {
            self.out.push(l);
        }
        self.now.indent = self.base() + if self.items > 0 { self.depth.clamp(1, DEEPEST) - 1 } else { 0 };
    }

    fn tag(&mut self, name: &str, tag: &str) {
        self.block(name, tag);
        self.open.tag(name, tag);
    }

    fn block(&mut self, name: &str, tag: &str) {
        let shut = tag.starts_with('/');
        match name {
            "ul" | "ol" => {
                self.flush();
                self.depth = if shut { self.depth.saturating_sub(1) } else { self.depth + 1 };
            }
            "li" => {
                self.items = if shut { self.items.saturating_sub(1) } else { self.items + 1 };
                self.ordered = true;
                self.flush();
            }
            "br" => self.now.text.push('\n'),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                if !shut && self.items == 0 {
                    let h = usize::from(name.as_bytes()[1] - b'0');
                    self.headings.retain(|&up| up < h);
                    self.now.indent = self.base();
                    self.headings.push(h);
                    self.ordered = true;
                }
            }
            // mehrere Absätze in einem Listenpunkt bleiben ein Punkt
            "p" | "div" | "blockquote" | "pre" if self.items > 0 => {
                if !shut && !self.now.text.trim().is_empty() {
                    self.now.text.push('\n');
                }
            }
            "p" | "div" | "blockquote" | "pre" => {
                self.flush();
                // Word schreibt Listen als Absätze: style='mso-list:l0 level2 lfo1'
                let list = value(tag, "style").filter(|_| !shut).and_then(|s| s.split("mso-list:").nth(1));
                if let Some(level) = list.and_then(|l| l.split("level").nth(1)).and_then(|l| l.split(|c: char| !c.is_ascii_digit()).next()?.parse::<usize>().ok()) {
                    self.ordered = true;
                    self.now.indent = self.base() + level.clamp(1, DEEPEST) - 1;
                }
            }
            "a" if !shut && self.now.text.trim().is_empty() => {
                self.now.link = value(tag, "href").map(crate::more::decode_entities).filter(|l| ["http://", "https://", "mailto:", "tel:"].iter().any(|p| starts(l, p)));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
