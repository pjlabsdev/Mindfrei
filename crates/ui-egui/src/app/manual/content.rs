//! Hilfedateien lesen: ein kleines Markdown mit Kapiteln (`# Titel {#id}`), Abschnitten (`##`),
//! Unterabschnitten (`###`), Absätzen, Aufzählungen (`- `, eingerückt `  - `), nummerierten
//! Schritten (`1. `), Tipps (`> `) und dem Platzhalter `{{tastenkuerzel}}` für die Liste aller
//! Tastenkürzel. Im Fließtext: `**fett**` und `` `Taste` ``.

use std::sync::OnceLock;

/// Hilfedateien je Sprache; fehlt eine Sprache, gilt Englisch.
const FILES: &[(&str, &str)] = &[
    ("de", include_str!("../../../../../assets/help/de.md")),
    ("en", include_str!("../../../../../assets/help/en.md")),
    ("es", include_str!("../../../../../assets/help/es.md")),
    ("fr", include_str!("../../../../../assets/help/fr.md")),
    ("pt", include_str!("../../../../../assets/help/pt.md")),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Abschnitt (`##`)
    Section(String),
    /// Unterabschnitt (`###`)
    Sub(String),
    Para(String),
    /// Aufzählungspunkt mit Einrückungsstufe (0, 1)
    Bullet(u8, String),
    /// nummerierter Schritt
    Step(u32, String),
    /// Hinweis im Kasten
    Tip(String),
    /// Liste aller Tastenkürzel aus der App
    Shortcuts,
}

#[derive(Debug, Clone)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

impl Chapter {
    /// Kurzbeschreibung für die Startseite: der erste Absatz, ohne Auszeichnung, gekürzt.
    pub fn summary(&self) -> String {
        let Some(Block::Para(t)) = self.blocks.iter().find(|b| matches!(b, Block::Para(_))) else { return String::new() };
        let plain: String = t.replace("**", "").replace('`', "");
        let first = plain.split_inclusive(". ").next().unwrap_or(&plain).trim().to_string();
        if first.chars().count() <= 120 {
            return first;
        }
        let cut: String = first.chars().take(117).collect();
        format!("{} …", cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a))
    }

    /// Abschnitte mit ihrem Text (für die Suche); der Teil vor dem ersten Abschnitt hat den Kapiteltitel.
    pub fn sections(&self) -> Vec<(Option<&str>, String)> {
        let mut out: Vec<(Option<&str>, String)> = vec![(None, self.title.clone())];
        for b in &self.blocks {
            match b {
                Block::Section(t) => out.push((Some(t.as_str()), t.clone())),
                Block::Sub(t) | Block::Para(t) | Block::Bullet(_, t) | Block::Step(_, t) | Block::Tip(t) => {
                    if let Some(last) = out.last_mut() {
                        last.1.push('\n');
                        last.1.push_str(t);
                    }
                }
                Block::Shortcuts => {
                    // die Tabelle der Tastenkürzel ist Teil des Kapitels, also auch durchsuchbar
                    if let Some(last) = out.last_mut() {
                        for (keys, what) in crate::app::settings::shortcuts() {
                            last.1.push('\n');
                            last.1.push_str(&format!("{} {}", crate::app::settings::keys(keys), crate::i18n::tr(what)));
                        }
                    }
                }
            }
        }
        out
    }
}

/// Liest eine Hilfedatei.
pub fn parse(src: &str) -> Vec<Chapter> {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut para = String::new();
    // Fortsetzungszeilen hängen an den letzten Aufzählungspunkt, Schritt oder Tipp
    let mut open_item = false;
    let flush = |chapters: &mut Vec<Chapter>, para: &mut String| {
        if !para.is_empty() {
            if let Some(c) = chapters.last_mut() {
                c.blocks.push(Block::Para(std::mem::take(para)));
            }
            para.clear();
        }
    };
    for raw in src.lines() {
        let line = raw.trim_end();
        let t = line.trim_start();
        if t.starts_with("<!--") {
            continue;
        }
        if t.is_empty() {
            flush(&mut chapters, &mut para);
            open_item = false;
            continue;
        }
        if let Some(h) = t.strip_prefix("# ") {
            flush(&mut chapters, &mut para);
            open_item = false;
            let (title, id) = match h.rsplit_once("{#") {
                Some((title, id)) => (title.trim().to_string(), id.trim_end_matches('}').trim().to_string()),
                None => (h.trim().to_string(), h.trim().to_lowercase()),
            };
            chapters.push(Chapter { id, title, blocks: Vec::new() });
            continue;
        }
        let Some(ch) = chapters.last_mut() else { continue };
        let block = if let Some(h) = t.strip_prefix("### ") {
            Some(Block::Sub(h.trim().into()))
        } else if let Some(h) = t.strip_prefix("## ") {
            Some(Block::Section(h.trim().into()))
        } else if t == "{{tastenkuerzel}}" {
            Some(Block::Shortcuts)
        } else if let Some(b) = t.strip_prefix("- ") {
            Some(Block::Bullet(u8::from(line.len() - t.len() >= 2), b.trim().into()))
        } else if let Some(b) = t.strip_prefix("> ") {
            Some(Block::Tip(b.trim().into()))
        } else if let Some((n, rest)) = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit())) {
            Some(Block::Step(n.parse().unwrap_or(1), rest.trim().into()))
        } else {
            None
        };
        match block {
            Some(b) => {
                if !para.is_empty() {
                    ch.blocks.push(Block::Para(std::mem::take(&mut para)));
                }
                open_item = matches!(b, Block::Bullet(..) | Block::Step(..) | Block::Tip(_));
                ch.blocks.push(b);
            }
            None if open_item => {
                if let Some(Block::Bullet(_, s) | Block::Step(_, s) | Block::Tip(s)) = ch.blocks.last_mut() {
                    s.push(' ');
                    s.push_str(t.trim_start_matches("> "));
                }
            }
            None => {
                if !para.is_empty() {
                    para.push(' ');
                }
                para.push_str(t);
            }
        }
    }
    flush(&mut chapters, &mut para);
    chapters
}

#[cfg(test)]
/// Hilfedatei einer Sprache (Code wie `de`), sonst die englische.
pub fn source(code: &str) -> &'static str {
    FILES.iter().find(|(c, _)| *c == code).or_else(|| FILES.iter().find(|(c, _)| *c == "en")).map(|f| f.1).unwrap_or_default()
}

#[cfg(test)]
/// Alle Sprachen mit eigener Hilfedatei.
pub fn codes() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|f| f.0)
}

/// Kapitel in der gewählten Sprache der Oberfläche.
pub fn chapters() -> &'static [Chapter] {
    static ALL: OnceLock<Vec<(&'static str, Vec<Chapter>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| FILES.iter().map(|(c, src)| (*c, parse(src))).collect());
    let code = crate::i18n::current().code;
    all.iter().find(|(c, _)| *c == code).or_else(|| all.iter().find(|(c, _)| *c == "en")).map(|x| x.1.as_slice()).unwrap_or_default()
}

/// Treffer der Suche: Kapitel, Abschnitt (None = Kapitelanfang) und Textausschnitt.
pub struct Hit {
    pub chapter: usize,
    pub section: Option<String>,
    pub title: String,
    pub snippet: String,
}

/// Sucht alle Wörter der Anfrage (ohne Groß-/Kleinschreibung) in den Abschnitten.
pub fn search(list: &[Chapter], query: &str) -> Vec<Hit> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (ci, ch) in list.iter().enumerate() {
        for (sec, text) in ch.sections() {
            let low = text.to_lowercase();
            if !words.iter().all(|w| low.contains(w.as_str())) {
                continue;
            }
            let title = match sec {
                Some(s) => format!("{} › {}", ch.title, s),
                None => ch.title.clone(),
            };
            hits.push(Hit { chapter: ci, section: sec.map(str::to_string), title, snippet: snippet(&text, &words[0]) });
        }
    }
    // Treffer im Titel zuerst
    hits.sort_by_key(|h| !words.iter().any(|w| h.title.to_lowercase().contains(w.as_str())));
    hits
}

/// Zeile mit dem ersten Vorkommen, gekürzt und ohne Auszeichnungen.
fn snippet(text: &str, word: &str) -> String {
    let line = text.lines().skip(1).find(|l| l.to_lowercase().contains(word)).or_else(|| text.lines().nth(1)).unwrap_or_default();
    let plain = line.replace("**", "").replace('`', "");
    let chars: Vec<char> = plain.chars().collect();
    let low: Vec<char> = plain.to_lowercase().chars().collect();
    let w: Vec<char> = word.chars().collect();
    let at = (0..low.len()).find(|&i| low[i..].starts_with(&w))
        .unwrap_or(0)
        .min(chars.len());
    let start = at.saturating_sub(40);
    let end = (start + 120).min(chars.len());
    let mut s: String = chars[start..end].iter().collect();
    if start > 0 {
        s.insert(0, '…');
    }
    if end < chars.len() {
        s.push('…');
    }
    s
}
