//! Word-Dokumente (.docx) öffnen: Überschriften und Listen werden Themen, Fließtext Notizen,
//! Tabellen und Bilder hängen am Thema darüber.

use super::*;
use crate::import::{parse_xml, El};
use crate::table::Table;
use std::collections::HashMap;

mod edges;
mod looks;
mod math;
mod notes;
mod tables;

type Zip<'a> = zip::ZipArchive<std::io::Cursor<&'a [u8]>>;

/// Rolle eines Absatzes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Titel des Dokuments
    Title,
    /// Überschrift 1–9
    Heading(usize),
    /// Listenpunkt mit Ebene ab 0
    Item(usize),
    Body,
    /// Zeile eines Inhaltsverzeichnisses
    Toc,
}

/// Was eine Absatzvorlage festlegt.
#[derive(Default)]
struct Style {
    name: String,
    based_on: String,
    outline: Option<usize>,
    list: Option<usize>,
    /// Textformat (`w:rPr`)
    look: Option<El>,
    /// Ausrichtung der Absätze (`w:jc`)
    align: Option<String>,
    /// Zeichenvorlage zu einer Absatzvorlage
    linked: bool,
    /// Tabellenvorlage mit ihren Teilen
    table: Option<El>,
}

enum Block {
    Para { kind: Kind, text: String, link: Option<String>, pictures: Vec<String>, notes: Vec<String>, feet: Vec<String>, look: (crate::engine::Look, f32), formula: Option<String> },
    Table(Table),
}

#[derive(Default)]
struct Doc {
    styles: HashMap<String, Style>,
    /// Vorlage der Absätze, die keine nennen, und Schriftgröße ohne Angabe
    normal: String,
    size: f32,
    /// Beziehungen des Dokuments: Kennung → Ziel
    rels: HashMap<String, String>,
    /// Kommentare: Kennung → Wortlaut wie am Punkt
    notes: HashMap<String, String>,
    /// Fuß- und Endnoten: Art und Kennung → Text
    feet: HashMap<String, String>,
}

/// Inhalt eines Absatzes neben seinem Text.
#[derive(Default)]
struct Found {
    link: Option<String>,
    pictures: Vec<String>,
    /// Kennungen der Kommentare
    notes: Vec<String>,
    /// Wortlaut der Fuß- und Endnoten
    feet: Vec<String>,
    runs: Vec<looks::Run>,
    /// Formel und ihr Text
    formula: Option<(String, String)>,
    /// in einer Tabellenzelle: was ihre Vorlagen vorgeben
    under: Option<crate::engine::Look>,
}

fn part(z: &mut Zip, name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut v = Vec::new();
    z.by_name(name).ok()?.take(200_000_000).read_to_end(&mut v).ok()?;
    Some(v)
}

fn xml_part(z: &mut Zip, name: &str) -> Option<El> {
    parse_xml(&String::from_utf8_lossy(&part(z, name)?)).ok()
}

fn number(e: Option<&El>) -> Option<usize> {
    e?.attr("val")?.parse().ok()
}

/// Listenebene aus `w:numPr`; Nummer 0 heißt „keine Liste“.
fn list_level(ppr: &El) -> Option<Option<usize>> {
    let n = ppr.child("numPr")?;
    if number(n.child("numId")) == Some(0) {
        return Some(None);
    }
    Some(Some(number(n.child("ilvl")).unwrap_or(0)))
}

impl Doc {
    fn read(z: &mut Zip) -> Doc {
        let mut styles = HashMap::new();
        let mut normal = String::new();
        let sheet = xml_part(z, "word/styles.xml");
        for s in sheet.iter().flat_map(|r| &r.children).flat_map(|r| &r.children).filter(|s| s.local() == "style") {
            let val = |k: &str| s.child(k).and_then(|e| e.attr("val")).unwrap_or("").to_string();
            let ppr = s.child("pPr");
            let id = s.attr("styleId").unwrap_or("").to_string();
            if s.attr("type") == Some("paragraph") && matches!(s.attr("default"), Some("1" | "true")) {
                normal.clone_from(&id);
            }
            styles.insert(
                id,
                Style {
                    name: val("name").to_lowercase(),
                    based_on: val("basedOn"),
                    outline: number(ppr.and_then(|p| p.child("outlineLvl"))),
                    list: ppr.and_then(list_level).flatten(),
                    look: s.child("rPr").cloned(),
                    align: ppr.and_then(|p| p.child("jc")).and_then(|j| j.attr("val")).map(String::from),
                    linked: s.child("link").is_some(),
                    table: (s.attr("type") == Some("table")).then(|| s.clone()),
                },
            );
        }
        // LibreOffice kennzeichnet sie nicht immer
        if normal.is_empty() {
            normal = styles.iter().find(|s: &(&String, &Style)| s.1.name == "normal").map(|s| s.0.clone()).unwrap_or_default();
        }
        let rels = xml_part(z, "word/_rels/document.xml.rels")
            .iter()
            .flat_map(|r| &r.children)
            .flat_map(|r| &r.children)
            .filter_map(|r| Some((r.attr("Id")?.to_string(), r.attr("Target")?.to_string())))
            .collect();
        Doc { styles, normal, size: looks::default_size(sheet.as_ref()), rels, notes: notes::read(z), feet: notes::feet(z) }
    }

    /// Rolle nach der Vorlage: eingebaute Vorlagen heißen in jeder Sprache von Word gleich („heading 1“).
    fn by_style(&self, id: &str) -> Option<Kind> {
        let mut at = id;
        // Vorlagen bauen aufeinander auf; ein Kreis darf nicht hängen bleiben
        for _ in 0..12 {
            // ohne eigene Vorlagendatei zählt die Kennung selbst („Heading1“, „berschrift1“)
            let (name, style) = match self.styles.get(at) {
                Some(s) => (s.name.clone(), Some(s)),
                None => (at.to_lowercase(), None),
            };
            let level = |prefix: &str| name.strip_prefix(prefix).map(|r| r.trim().parse::<usize>().unwrap_or(1));
            if name == "title" || name == "titel" {
                return Some(Kind::Title);
            }
            if name.starts_with("toc") {
                return Some(Kind::Toc);
            }
            if let Some(n) = level("heading").or_else(|| level("überschrift")).or_else(|| level("berschrift")) {
                return Some(Kind::Heading(n.clamp(1, 9)));
            }
            if let Some(o) = style.and_then(|s| s.outline).filter(|o| *o < 9) {
                return Some(Kind::Heading(o + 1));
            }
            if let Some(l) = style.and_then(|s| s.list) {
                return Some(Kind::Item(l));
            }
            // „List Bullet 2“ ist die zweite Ebene; „List Paragraph“ allein ist nur ein Einzug
            let flat = name.replace(' ', "");
            if let Some(rest) = ["listbullet", "listnumber", "aufzählungszeichen", "listennummer"].iter().find_map(|p| flat.strip_prefix(p)) {
                return Some(Kind::Item(rest.parse::<usize>().unwrap_or(1).clamp(1, 9) - 1));
            }
            at = &style?.based_on;
            if at.is_empty() {
                return None;
            }
        }
        None
    }

    fn kind(&self, p: &El) -> Kind {
        let Some(ppr) = p.child("pPr") else { return Kind::Body };
        let style = ppr.child("pStyle").and_then(|s| s.attr("val")).and_then(|id| self.by_style(id));
        if let Some(k @ (Kind::Title | Kind::Heading(_) | Kind::Toc)) = style {
            return k;
        }
        if let Some(o) = number(ppr.child("outlineLvl")).filter(|o| *o < 9) {
            return Kind::Heading(o + 1);
        }
        match list_level(ppr) {
            Some(Some(l)) => Kind::Item(l),
            Some(None) => Kind::Body,
            None => style.unwrap_or(Kind::Body),
        }
    }

    /// Text, erster Link, Bilder und Kommentare eines Absatzes; gelöschter Text und Feldanweisungen zählen nicht.
    fn inline(&self, e: &El, text: &mut String, found: &mut Found) {
        for c in &e.children {
            self.piece(c, text, found);
        }
    }

    fn piece(&self, c: &El, text: &mut String, found: &mut Found) {
        match c.local() {
            "t" => text.push_str(&c.all_text()),
            "tab" | "ptab" => text.push(' '),
            "br" if c.attr("type").is_some_and(|t| t != "textWrapping") => {}
            "br" | "cr" => text.push('\n'),
            "noBreakHyphen" => text.push('\u{2011}'),
            "pPr" | "rPr" | "sectPr" | "tcPr" | "del" | "moveFrom" | "delText" | "instrText" | "Fallback" => {}
            "oMath" => {
                let (tex, shown) = math::read(c);
                text.push_str(&shown);
                found.runs.push((shown.len(), None));
                found.formula = tex.map(|t| (t, shown));
            }
            "blip" => found.pictures.extend(c.attr("embed").and_then(|id| self.rels.get(id)).cloned()),
            "commentReference" => found.notes.extend(c.attr("id").map(String::from)),
            kind @ ("footnoteReference" | "endnoteReference") => {
                found.feet.extend(c.attr("id").and_then(|id| self.feet.get(&format!("{}{id}", &kind[..3]))).cloned());
            }
            name => {
                if name == "p" && !text.is_empty() {
                    text.push('\n');
                }
                if name == "hyperlink" && found.link.is_none() {
                    found.link = c.attr("id").and_then(|id| self.rels.get(id)).cloned();
                }
                let (from, runs) = (text.len(), found.runs.len());
                crate::model::deep(|| self.inline(c, text, found));
                // ein Textfeld im Textstück hat eigene Stücke
                if name == "r" && text.len() > from && found.runs.len() == runs {
                    let look = (!text[from..].trim().is_empty()).then(|| self.look(found.under.clone().unwrap_or_default(), c));
                    found.runs.push((text.len() - from, look));
                }
                if name == "hyperlink" {
                    found.runs[runs..].iter_mut().filter_map(|r| r.1.as_mut()).for_each(crate::engine::Look::linked);
                }
            }
        }
    }

    fn blocks(&self, e: &El, out: &mut Vec<Block>) {
        for c in &e.children {
            match c.local() {
                "p" => {
                    let (mut text, mut found) = (String::new(), Found::default());
                    self.inline(c, &mut text, &mut found);
                    let text = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
                    let kind = self.kind(c);
                    if kind != Kind::Toc && !(text.is_empty() && found.pictures.is_empty()) {
                        let notes = found.notes.iter().filter_map(|id| self.notes.get(id)).cloned().collect();
                        // die Aufgabe, die der eigene Export dahinter schreibt, ist nicht formatiert
                        let tail = split_task(&text).map_or(0, |t| text.len() - t.0.len());
                        let look = self.shared(c, found.runs, tail);
                        // steht sie allein im Absatz, bleibt sie eine Formel
                        let formula = found.formula.filter(|(_, t)| t.trim() == text).map(|f| f.0);
                        out.push(Block::Para { kind, look, text, formula, link: found.link, pictures: found.pictures, notes, feet: found.feet });
                    }
                }
                "tbl" => out.extend(self.table(c).into_iter().map(Block::Table)),
                "sectPr" | "del" | "moveFrom" => {}
                // Inhaltssteuerelemente, eingefügte Bereiche
                _ => crate::model::deep(|| self.blocks(c, out)),
            }
        }
    }
}

/// Aufgabenangaben, die der eigene Export an die Zeile hängt: „Text  (Start: …, Ende: …)“.
fn split_task(text: &str) -> Option<(&str, Vec<(&'static str, &str)>)> {
    let (head, tail) = text.strip_suffix(')')?.rsplit_once("  (")?;
    let parts = tail.split(", ").map(|p| p.split_once(": ").and_then(|(k, v)| Some((crate::office::known(k).filter(|k| crate::model::TASK_KEYS.contains(k))?, v)))).collect::<Option<Vec<_>>>()?;
    Some((head, parts))
}

fn note(m: &mut Map, id: NodeId, t: &str) {
    // Tags schreibt der eigene Export als Absatz unter den Punkt
    if let Some(tags) = t.split_once(": ").filter(|(k, _)| crate::office::known(k) == Some(crate::model::TAGS)).map(|(_, v)| v).filter(|v| !v.contains('\n') && m.nodes[id].tags().is_empty()) {
        return m.nodes[id].set_attr(crate::model::TAGS, Some(tags.trim()));
    }
    let n = &mut m.nodes[id].note;
    if !n.is_empty() {
        n.push('\n');
    }
    n.push_str(t);
}

/// Word-Dokument: Überschriften werden Ebenen, Listenabsätze Unterpunkte, Text Notizen.
/// Ein Dokument ganz ohne Überschriften und Listen bekommt je Absatz ein Thema.
pub fn from_docx(bytes: &[u8], title: &str) -> Result<Map> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let body = part(&mut z, "word/document.xml").ok_or("kein Word-Dokument (word/document.xml fehlt)")?;
    let root = parse_xml(&String::from_utf8_lossy(&body))?;
    let doc = Doc::read(&mut z);
    let mut blocks = Vec::new();
    doc.blocks(&root, &mut blocks);

    let level = |k: &Kind| match k {
        Kind::Title => Some(0),
        Kind::Heading(n) => Some(*n),
        _ => None,
    };
    let levels: Vec<usize> = blocks.iter().filter_map(|b| if let Block::Para { kind, .. } = b { level(kind) } else { None }).collect();
    let min = levels.iter().copied().min().unwrap_or(1);
    // genau eine oberste Überschrift, und sie steht als erste: sie ist das zentrale Thema
    let single_top = levels.first() == Some(&min) && levels.iter().filter(|&&l| l == min).count() == 1;
    let structured = blocks.iter().any(|b| matches!(b, Block::Para { kind: Kind::Heading(_) | Kind::Item(_), .. }));

    let mut m = Map::new(title);
    let mut headings = vec![m.root];
    let mut list: Vec<(usize, NodeId)> = Vec::new();
    let mut last = m.root;
    for b in blocks {
        match b {
            Block::Para { kind, text, link, pictures, notes, feet, formula, look: (look, base) } => {
                let id = match kind {
                    _ if text.is_empty() => None,
                    Kind::Title | Kind::Heading(_) => {
                        list.clear();
                        let depth = level(&kind).unwrap_or(min) - min + usize::from(!single_top);
                        if depth == 0 {
                            Some(m.root)
                        } else {
                            headings.truncate(depth);
                            let parent = headings.last().copied().unwrap_or(m.root);
                            let id = m.add_child(parent, "");
                            headings.push(id);
                            Some(id)
                        }
                    }
                    Kind::Item(l) => {
                        while list.last().is_some_and(|&(k, _)| k >= l) {
                            list.pop();
                        }
                        let parent = list.last().map(|x| x.1).or(headings.last().copied()).unwrap_or(m.root);
                        let id = m.add_child(parent, "");
                        list.push((l, id));
                        Some(id)
                    }
                    _ if !structured => {
                        let r = m.root;
                        Some(m.add_child(r, ""))
                    }
                    _ => None,
                };
                match id {
                    Some(id) => {
                        let one = text.replace('\n', " ");
                        let n = &mut m.nodes[id];
                        match split_task(&one) {
                            Some((head, parts)) => {
                                n.text = head.to_string();
                                for (k, v) in parts {
                                    // lesbar geschrieben: „05.01.2026“, „40 %“
                                    let date = crate::model::normalize_date(v).filter(|_| [crate::model::TASK_START, crate::model::TASK_END].contains(&k));
                                    let plain = if k == crate::model::TASK_PROGRESS { v.trim_end_matches('%').trim_end() } else { v };
                                    n.set_attr(k, Some(date.as_deref().unwrap_or(plain)));
                                }
                            }
                            None => n.text = one,
                        }
                        n.link = link;
                        look.apply(n, base);
                        if look.light() {
                            m.set_bold(id, false);
                        }
                        last = id;
                    }
                    None if formula.is_some() && m.nodes[last].formula.is_none() => m.nodes[last].formula = formula,
                    None if !text.is_empty() => {
                        // der eigene Export schreibt den Link als eigene Zeile: sie ist keine Notiz. Als Ziel sind
                        // Umlaute und Leerzeichen darin umschrieben, der Text zeigt ihn, wie er war
                        let link = link.map(|l| if crate::office::web_link(&text).as_deref() == Some(l.trim()) { text.trim().to_string() } else { l });
                        if m.nodes[last].link.is_some() || link.as_deref().map(str::trim) != Some(text.trim()) {
                            note(&mut m, last, &text);
                        }
                        // ein Absatz, der nur aus einem Link besteht, ist der Link des Themas
                        if m.nodes[last].link.is_none() {
                            m.nodes[last].link = link;
                        }
                    }
                    None => {}
                }
                m.nodes[last].attributes.extend(notes.into_iter().map(|c| (crate::model::COMMENT.to_string(), c)));
                // die Fußnoten eines Absatzes stehen in der Notiz, unter seinem Text
                for t in feet {
                    note(&mut m, last, &t);
                }
                for p in pictures {
                    let name = if let Some(abs) = p.strip_prefix('/') { abs.to_string() } else { format!("word/{p}") };
                    let Some(uri) = part(&mut z, &name).and_then(|b| crate::media::embed_bytes(&b).ok()) else { continue };
                    let at = if m.nodes[last].image.is_none() { last } else { m.add_child(last, "") };
                    m.nodes[at].image = Some(uri.into());
                }
            }
            Block::Table(t) => {
                let at = if last != m.root && m.nodes[last].table.is_none() { last } else { m.add_child(last, "") };
                t.store(&mut m.nodes[at]);
            }
        }
    }
    Ok(m)
}

#[cfg(test)]
#[path = "docx_in_tests.rs"]
mod tests;
