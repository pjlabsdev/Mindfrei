//! Gliederung im PDF: Jeder Punkt bekommt eine Marke, an der Vorleseprogramme die Reihenfolge und
//! die Ebene erkennen (Überschrift 1 bis 6, dann Absatz), Bilder tragen ihren Alternativtext.
//!
//! Das PDF entsteht aus einem SVG und kennt keine Punkte mehr. Beim Zeichnen steht deshalb vor
//! jedem Punkt eine winzige Fläche, deren Farbe seine Nummer trägt; [`apply`] ersetzt sie im
//! fertigen PDF durch die Marke. Die Flächen am Anfang und am Ende liegen auf den Ecken des
//! Punkts: Daran erkennt [`links`], wo im PDF ein Link anzuklicken ist und wohin er springt.

use crate::model::{Map, NodeId};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, text_string, Dictionary, Document, Object, ObjectId, Stream};
use egui::Rect;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

mod links;

/// Was eine Nummer bedeutet. Sortiert nach Seite und Platz in der Gliederung.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tag {
    /// Seite, Platz in Leserichtung, Teil des Punkts (0 Text, 1 Bild, 2 Callout)
    order: (usize, usize, u8),
    role: &'static str,
    alt: Option<String>,
    /// Kennung des Punkts und sein Link; nur am Text des Punkts
    uid: String,
    link: Option<String>,
}

#[derive(Default)]
struct Collector {
    tags: Vec<Tag>,
    page: usize,
    /// Platz in Leserichtung und Ebene je Punkt der Seite
    place: HashMap<NodeId, (usize, usize)>,
    /// offener Punkt: Bilder unterbrechen ihn
    open: Option<usize>,
    /// Platz des offenen Punkts
    area: Option<Rect>,
}

thread_local! {
    static COLLECTOR: RefCell<Option<Collector>> = const { RefCell::new(None) };
}

/// Mehr Nummern passen nicht in die Farbe.
const MAX: usize = 0xFFFF;
/// So weit draußen ginge die winzige Fläche beim Rechnen verloren
const FAR: f32 = 50_000.0;
/// Element der Gliederung je Stelle in der Reihenfolge: Objekt, Tag und seine Inhalte
type Elements = BTreeMap<(usize, usize, u8), (ObjectId, usize, Vec<Object>)>;

/// Rotwert der Fläche am Anfang und am Ende
const BEGIN: u8 = 1;
const END: u8 = 2;
/// Kantenlänge der Fläche
const SIZE: f32 = 0.02;
/// Stelle ohne Platz in der Gliederung
const NO_ROLE: &str = "";
const ROLES: [&str; 6] = ["H1", "H2", "H3", "H4", "H5", "H6"];

/// Führt `f` aus und sammelt dabei die Marken aller gezeichneten Punkte.
pub(super) fn collect<R>(f: impl FnOnce() -> R) -> (R, Vec<Tag>) {
    COLLECTOR.set(Some(Collector::default()));
    let r = f();
    (r, COLLECTOR.take().map(|c| c.tags).unwrap_or_default())
}

/// Eine Seite beginnt.
pub(super) fn page(map: &Map) {
    COLLECTOR.with_borrow_mut(|c| {
        let Some(c) = c else { return };
        c.page += 1;
        c.place = map.preorder().into_iter().enumerate().map(|(i, id)| (id, (i, map.depth(id)))).collect();
    });
}

fn mark(red: u8, n: usize, area: Option<Rect>) -> String {
    let at = area.map(|a| if red == BEGIN { a.min } else { a.max }).filter(|p| p.x.abs().max(p.y.abs()) < FAR).unwrap_or_default();
    format!("<path d=\"M{} {}h{SIZE}v{SIZE}h-{SIZE}z\" fill=\"#{red:02x}{n:04x}\"/>\n", at.x, at.y)
}

fn begin(c: &mut Collector, tag: Tag) -> Option<String> {
    let n = c.tags.iter().rposition(|t| t.order == tag.order).unwrap_or_else(|| {
        c.tags.push(tag);
        c.tags.len() - 1
    });
    if n > MAX {
        return None;
    }
    c.open = Some(n);
    Some(mark(BEGIN, n, c.area))
}

/// Text vor dem Punkt an der Stelle `area`; leer, wenn nicht gesammelt wird. `callout`: die Sprechblase des Punkts.
pub(super) fn node(map: &Map, id: NodeId, area: Rect, callout: bool) -> String {
    COLLECTOR.with_borrow_mut(|c| {
        let c = c.as_mut()?;
        let (at, depth) = *c.place.get(&id)?;
        let role = if callout { "P" } else { ROLES.get(depth).copied().unwrap_or("P") };
        c.area = Some(area);
        let n = &map.nodes[id];
        let (uid, link) = if callout { Default::default() } else { (n.uid.clone(), n.link.as_deref().and_then(links::target)) };
        begin(c, Tag { order: (c.page, at, if callout { 2 } else { 0 }), role, alt: None, uid, link })
    })
    .unwrap_or_default()
}

/// Nur die Stelle eines Punkts, für Links: Ansichten aus einzelnen Formen haben keine Gliederung.
pub(super) fn spot(map: &Map, id: NodeId, area: Rect) -> String {
    let n = &map.nodes[id];
    if n.uid.is_empty() && n.link.is_none() {
        return String::new();
    }
    COLLECTOR
        .with_borrow_mut(|c| {
            let c = c.as_mut()?;
            c.area = Some(area);
            let order = (c.page, c.place.get(&id)?.0, 0);
            begin(c, Tag { order, role: NO_ROLE, alt: None, uid: n.uid.clone(), link: n.link.as_deref().and_then(links::target) })
        })
        .map_or_else(String::new, |start| start + &end())
}

/// Text nach dem Punkt.
pub(super) fn end() -> String {
    COLLECTOR
        .with_borrow_mut(|c| {
            let c = c.as_mut()?;
            Some(mark(END, c.open.take()?, c.area))
        })
        .unwrap_or_default()
}

/// Bild im offenen Punkt: beendet dessen Marke, danach setzt [`resume`] sie fort.
pub(super) fn figure(alt: &str) -> (String, Option<usize>) {
    let text = end();
    COLLECTOR.with_borrow_mut(|c| {
        let Some((c, n)) = c.as_mut().zip(text_number(&text)) else { return (String::new(), None) };
        let (page, at, _) = c.tags[n].order;
        let start = begin(c, Tag { order: (page, at, 1), role: "Figure", alt: Some(alt.to_string()), uid: String::new(), link: None }).unwrap_or_default();
        (format!("{text}{start}"), Some(n))
    })
}

pub(super) fn resume(n: Option<usize>) -> String {
    let done = end();
    COLLECTOR.with_borrow_mut(|c| {
        let Some((c, n)) = c.as_mut().zip(n) else { return done.clone() };
        c.open = Some(n);
        format!("{done}{}", mark(BEGIN, n, c.area))
    })
}

fn text_number(mark: &str) -> Option<usize> {
    let hex = mark.split("fill=\"#").nth(1)?.get(2..6)?;
    usize::from_str_radix(hex, 16).ok()
}

/// Sucht in den Anweisungen eine Fläche mit Nummer: Länge der Anweisungen, Anfang?, Nummer.
/// Sie steht als `q … r g b sc … m l l l h f … Q` allein zwischen Sichern und Wiederherstellen.
fn read_mark(ops: &[Operation]) -> Option<(usize, bool, usize)> {
    let num = |o: &Object| o.as_float().ok();
    let mut color = None;
    let mut path: Vec<(f32, f32)> = Vec::new();
    let mut filled = false;
    for (i, op) in ops.iter().take(16).enumerate() {
        let v: Vec<f32> = op.operands.iter().filter_map(num).collect();
        match op.operator.as_str() {
            "q" if i == 0 => {}
            _ if i == 0 => return None,
            "cm" | "cs" | "gs" | "h" | "re" if op.operator != "re" => {}
            "re" if v.len() == 4 => path.extend([(v[0], v[1]), (v[0] + v[2], v[1] + v[3])]),
            "sc" | "scn" | "rg" if v.len() == 3 => color = Some([v[0], v[1], v[2]].map(|c| (c * 255.0).round() as i32)),
            "m" | "l" if v.len() == 2 => path.push((v[0], v[1])),
            "f" | "f*" | "F" => filled = true,
            "Q" => {
                let [r, g, b] = color.filter(|_| filled)?;
                let tiny = path.len() >= 2 && path.iter().all(|p| (p.0 - path[0].0).abs() <= SIZE * 1.5 && (p.1 - path[0].1).abs() <= SIZE * 1.5);
                let red = u8::try_from(r).ok().filter(|r| tiny && matches!(*r, BEGIN | END))?;
                return Some((i + 1, red == BEGIN, (g * 256 + b) as usize));
            }
            _ => return None,
        }
    }
    None
}

/// Ersetzt die Flächen durch Marken; liefert die Nummern in der Reihenfolge der MCID. `None`: keine Flächen.
fn rewrite(ops: Vec<Operation>, tags: &[Tag]) -> Option<(Vec<Operation>, Vec<usize>)> {
    let before = ops.len();
    let (mut out, mut used) = (Vec::with_capacity(ops.len()), Vec::new());
    let mut open = false;
    let mut i = 0;
    while i < ops.len() {
        match read_mark(&ops[i..]).filter(|m| m.2 < tags.len()) {
            Some((len, _, n)) if tags[n].role == NO_ROLE => i += len,
            Some((len, begin, n)) => {
                if std::mem::replace(&mut open, begin) {
                    out.push(Operation::new("EMC", vec![]));
                }
                if begin {
                    out.push(Operation::new("BDC", vec![Object::Name(tags[n].role.into()), Object::Dictionary(dictionary! { "MCID" => used.len() as i64 })]));
                    used.push(n);
                }
                i += len;
            }
            None => {
                out.push(ops[i].clone());
                i += 1;
            }
        }
    }
    if open {
        out.push(Operation::new("EMC", vec![]));
    }
    (!used.is_empty() || out.len() < before).then_some((out, used))
}

/// Seite, auf der ein eingebettetes Bild zuerst steht.
fn first_pages(doc: &Document) -> HashMap<ObjectId, ObjectId> {
    let mut out = HashMap::new();
    for page in doc.get_pages().into_values() {
        let mut todo: Vec<&Dictionary> = doc.get_dictionary(page).into_iter().collect();
        while let Some(d) = todo.pop() {
            let resources = d.get(b"Resources").ok().and_then(|r| doc.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
            let Some(x) = resources.and_then(|r| r.get(b"XObject").ok()).and_then(|x| doc.dereference(x).ok()).and_then(|x| x.1.as_dict().ok()) else { continue };
            for (_, v) in x.iter() {
                let Ok(id) = v.as_reference() else { continue };
                if out.insert(id, page).is_none() {
                    todo.extend(doc.get_object(id).ok().and_then(|o| o.as_stream().ok()).map(|s| &s.dict));
                }
            }
        }
        for id in doc.get_page_contents(page) {
            out.entry(id).or_insert(page);
        }
    }
    out
}

/// Baut die Gliederung und die Links ins Dokument. Ohne Marken bleibt es, wie es ist.
pub(super) fn apply(doc: &mut Document, tags: &[Tag], lang: &str) -> lopdf::Result<()> {
    if tags.is_empty() {
        return Ok(());
    }
    links::add(doc, tags)?;
    let pages = first_pages(doc);
    let own_page: Vec<ObjectId> = doc.get_pages().into_values().collect();
    // je Strom: Nummer im Verzeichnis, Seite, Marken
    let mut streams: Vec<(ObjectId, ObjectId, Vec<usize>)> = Vec::new();
    let mut ids: Vec<(ObjectId, ObjectId)> = pages.into_iter().collect();
    ids.sort_unstable();
    for (id, page) in ids {
        let Ok(s) = doc.get_object(id).and_then(Object::as_stream) else { continue };
        if s.dict.get(b"Subtype").is_ok_and(|t| t.as_name().is_ok_and(|n| n != b"Form")) {
            continue;
        }
        let plain = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
        let Ok(content) = Content::decode(&plain) else { continue };
        let Some((operations, used)) = rewrite(content.operations, tags) else { continue };
        let mut dict = s.dict.clone();
        for key in [&b"Filter"[..], b"DecodeParms", b"Length"] {
            dict.remove(key);
        }
        let is_page = own_page.contains(&page) && doc.get_page_contents(page).contains(&id);
        let n = streams.len() as i64;
        if used.is_empty() {
            // nur Stellen von Links
        } else if is_page {
            doc.get_object_mut(page)?.as_dict_mut()?.set("StructParents", n);
        } else {
            dict.set("StructParents", n);
        }
        let mut s = Stream::new(dict, Content { operations }.encode()?);
        // unverkleinert ist es auch gültig
        let _ = s.compress();
        doc.set_object(id, s);
        if !used.is_empty() {
            streams.push((id, page, used));
        }
    }
    if streams.is_empty() {
        doc.catalog_mut()?.set("Lang", text_string(&lang.replace('_', "-")));
        return Ok(());
    }
    let (root, document) = (doc.new_object_id(), doc.new_object_id());
    let mut elements: Elements = BTreeMap::new();
    let mut parents: Vec<Object> = Vec::new();
    for (n, (id, page, used)) in streams.iter().enumerate() {
        let is_page = doc.get_page_contents(*page).contains(id);
        let mut list = Vec::new();
        for (mcid, &tag) in used.iter().enumerate() {
            let mut mcr = dictionary! { "Type" => "MCR", "Pg" => *page, "MCID" => mcid as i64 };
            if !is_page {
                mcr.set("Stm", *id);
            }
            let e = elements.entry(tags[tag].order).or_insert_with(|| (doc.new_object_id(), tag, Vec::new()));
            e.2.push(mcr.into());
            list.push(Object::Reference(e.0));
        }
        let list = doc.add_object(list);
        parents.extend([Object::Integer(n as i64), list.into()]);
    }
    let kids: Vec<Object> = elements.values().map(|e| e.0.into()).collect();
    for (id, tag, k) in elements.into_values() {
        let mut d = dictionary! { "Type" => "StructElem", "S" => tags[tag].role, "P" => document, "K" => k };
        if let Some(alt) = &tags[tag].alt {
            d.set("Alt", text_string(alt));
        }
        doc.set_object(id, d);
    }
    doc.set_object(document, dictionary! { "Type" => "StructElem", "S" => "Document", "P" => root, "K" => kids });
    let tree = doc.add_object(dictionary! { "Nums" => parents });
    doc.set_object(root, dictionary! { "Type" => "StructTreeRoot", "K" => vec![document.into()], "ParentTree" => tree, "ParentTreeNextKey" => streams.len() as i64 });
    let catalog = doc.catalog_mut()?;
    catalog.set("StructTreeRoot", root);
    catalog.set("MarkInfo", dictionary! { "Marked" => true });
    catalog.set("Lang", text_string(&lang.replace('_', "-")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::*;

    /// Gliederung eines PDFs: Rolle, Alternativtext und Anzahl der Stellen.
    fn outline(pdf: &[u8]) -> Vec<(String, Option<String>, usize)> {
        let doc = Document::load_mem(pdf).unwrap();
        let dict = |o: &Object| doc.dereference(o).unwrap().1.as_dict().unwrap().clone();
        let tree = dict(doc.catalog().unwrap().get(b"StructTreeRoot").unwrap());
        let document = dict(&tree.get(b"K").unwrap().as_array().unwrap()[0]);
        let kids = document.get(b"K").unwrap().as_array().unwrap().clone();
        kids.iter()
            .map(|k| {
                let e = dict(k);
                let alt = e.get(b"Alt").ok().map(|a| lopdf::decode_text_string(a).unwrap());
                (String::from_utf8(e.get(b"S").unwrap().as_name().unwrap().to_vec()).unwrap(), alt, e.get(b"K").unwrap().as_array().unwrap().len())
            })
            .collect()
    }

    /// Alle Marken sind geschlossen, und keine Fläche ist übrig.
    fn balanced(pdf: &[u8]) -> usize {
        let doc = Document::load_mem(pdf).unwrap();
        let mut marks = 0;
        for o in doc.objects.values() {
            let Ok(s) = o.as_stream() else { continue };
            let Ok(c) = s.decompressed_content().map_err(drop).and_then(|c| Content::decode(&c).map_err(drop)) else { continue };
            let count = |name: &str| c.operations.iter().filter(|o| o.operator == name).count();
            assert_eq!(count("BDC"), count("EMC"));
            assert!((0..c.operations.len()).all(|i| read_mark(&c.operations[i..]).is_none()));
            marks += count("BDC");
        }
        marks
    }

    #[test]
    fn a_pdf_lists_its_topics_in_reading_order() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "Erstens");
        let b = m.add_child(a, "Darunter");
        m.add_child(m.root, "Zweitens");
        m.nodes[b].image = Some("clip:rocket".to_string().into());
        m.nodes[b].set_prop(mindfrei_core::imaging::P_IMG_ALT, Some("Eine Rakete"));
        m.nodes[a].callout = Some("Hinweis".into());
        let mut app = headless::app(m);
        let pdf = app.export_pages("pdf", &mindfrei_core::export::Selection::default()).unwrap().remove(0);
        let got = outline(&pdf);
        let roles: Vec<&str> = got.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(roles, ["H1", "H2", "P", "H3", "Figure", "H2"], "{got:?}");
        assert_eq!(got[4].1.as_deref(), Some("Eine Rakete"));
        // das Bild unterbricht den Punkt: zwei Stellen, ein Eintrag
        assert_eq!(got[3].2, 2);
        assert_eq!(balanced(&pdf), 7);
        // Bilder und SVG enthalten keine Marken
        let svg = app.export_pages("svg", &mindfrei_core::export::Selection::default()).unwrap().remove(0);
        assert!(!String::from_utf8(svg).unwrap().contains("h0.02v0.02"));
    }
}
