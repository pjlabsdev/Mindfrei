//! Persönliche Angaben vor dem Weitergeben finden und entfernen, wie die Dokumentprüfung in Word.

use crate::comments::Comment;
use crate::engine::{always, cmd, CommandSpec, Session};
use crate::links::{resolve, LinkTarget};
use crate::model::{Map, Node, COMMENT, P_ATTACH, P_REMIND, TASK_OWNER};
use crate::page::PageSetup;
use crate::spell::P_IGNORE;
use crate::track::Change;
use serde_json::{json, Value as Json};

/// Was gesucht wird: Kennung für Befehle und deutscher Name.
pub const KINDS: [(&str, &str); 11] = [
    ("authors", "Namen in Kommentaren und Änderungen"),
    ("comments", "Kommentare"),
    ("notes", "Notizen"),
    ("owners", "Verantwortliche in Aufgaben"),
    ("reminders", "Erinnerungen"),
    ("document", "Verfasser und Firma in den Dokumenteigenschaften"),
    ("titleBlock", "Angaben im Schriftkopf, in Kopf- und Fußzeile"),
    ("paths", "Links zu Dateien auf diesem Rechner"),
    ("photos", "Aufnahmeort und Kameradaten in Bildern"),
    ("attachments", "Angehängte Dateien"),
    ("hidden", "Verborgene Angaben (ignorierte Wörter, Daten anderer Programme)"),
];

/// Ein Fund: Art, Anzahl und einige Beispiele.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: &'static str,
    pub name: &'static str,
    pub count: usize,
    pub examples: Vec<String>,
}

const EXAMPLES: usize = 3;

/// Bedingungen von Filter, Regeln und Ansichten: Auch dort stehen Namen von Verantwortlichen.
const CONDITIONS: [&str; 3] = [crate::filter::P_FILTER, crate::rules::P_RULES, crate::views::P_VIEWS];

/// Nimmt alle Namen aus einer Bedingung und gibt sie zurück.
fn take_owners(v: &mut Json, out: &mut Vec<String>) {
    match v {
        Json::Object(o) => {
            if let Some(Json::Array(l)) = o.remove("owners") {
                out.extend(l.iter().filter_map(|x| x.as_str().map(String::from)));
            }
            o.values_mut().for_each(|x| take_owners(x, out));
        }
        Json::Array(l) => l.iter_mut().for_each(|x| take_owners(x, out)),
        _ => {}
    }
}

fn condition_owners(m: &Map) -> Vec<String> {
    let mut out = Vec::new();
    for mut v in CONDITIONS.iter().filter_map(|k| serde_json::from_str::<Json>(m.nodes[m.root].prop(k)?).ok()) {
        take_owners(&mut v, &mut out);
    }
    out
}

/// Eigene Eigenschaften, die nichts mit Aussehen oder Inhalt zu tun haben, und alles, was andere
/// Programme in die Datei geschrieben haben (etwa wann ein Punkt angelegt wurde).
fn hidden_attr(key: &str) -> bool {
    key == P_IGNORE || !key.starts_with("MINDFREI_")
}

/// Zeigt der Link auf eine Datei an einem festen Ort auf einem Rechner? Links relativ zur Map
/// verraten nichts.
fn local(link: &str) -> bool {
    match resolve(link, None) {
        Some(LinkTarget::File(p)) => p.has_root() || link.starts_with('~') || link.as_bytes().get(1) == Some(&b':'),
        _ => false,
    }
}

/// Feste Texte des Blatts; Platzhalter wie {datum} zählen nicht.
fn sheet_texts(p: &PageSetup) -> Vec<String> {
    let own = |t: &str| !t.trim().is_empty() && !(t.trim().starts_with('{') && t.trim().ends_with('}'));
    let fields = p.title_block.fields.iter().filter(|f| own(&f.1)).map(|(a, b)| if a.is_empty() { b.clone() } else { format!("{a}: {b}") });
    fields.chain(p.header.iter().chain(&p.footer).filter(|t| own(t)).cloned()).collect()
}

fn clear_sheet(p: &mut PageSetup) {
    let left = sheet_texts(p);
    for (name, v) in &mut p.title_block.fields {
        if left.contains(v) || left.contains(&format!("{name}: {v}")) {
            v.clear();
        }
    }
    for t in p.header.iter_mut().chain(&mut p.footer).filter(|t| left.contains(t)) {
        t.clear();
    }
}

/// Verknüpftes Bild an einem festen Ort auf einem Rechner; eingebettete und Cliparts verraten nichts.
fn local_picture(key: &str) -> bool {
    !crate::media::is_embedded(key) && !crate::media::is_clipart(key) && local(key)
}

/// Eingebettete Bilder eines Punkts, auch die in seinen Eigenschaften (Hintergrund der Seite).
fn pictures(n: &Node) -> impl Iterator<Item = &str> {
    n.image.as_deref().into_iter().chain(n.extra_attrs.iter().map(|a| a.1.as_str())).filter(|v| crate::media::is_embedded(v))
}

/// Trägt das Bild Angaben der Kamera? Der Fund nennt nur seine Art, nicht seinen Inhalt.
fn photo(key: &str) -> Option<String> {
    crate::media::clean_uri(key)?;
    key.strip_prefix("data:image/")?.split([';', ',']).next().map(str::to_uppercase)
}

/// Früherer Wert einer Art, den eine noch offene Änderung aufhebt.
fn old_value<'a>(kind: &str, c: &'a Change) -> Option<&'a str> {
    let picture = c.old.get("image").and_then(Json::as_str).filter(|v| (kind == "paths" && local_picture(v)) || (kind == "photos" && photo(v).is_some()));
    if picture.is_some() {
        return picture;
    }
    let key = match kind {
        "notes" => "note".to_string(),
        "paths" => "link".to_string(),
        "owners" => format!("attr:{TASK_OWNER}"),
        "reminders" => format!("prop:{P_REMIND}"),
        "attachments" => format!("prop:{P_ATTACH}"),
        _ => return None,
    };
    c.old.get(&key).and_then(Json::as_str).filter(|v| !v.trim().is_empty() && (kind != "paths" || local(v)))
}

/// Funde einer Art an einem Punkt, auch in dem, was offene Änderungen aufheben.
fn at_node(kind: &str, n: &Node) -> Vec<String> {
    let mut all = now(kind, n);
    let old = n.changes.iter().filter_map(|c| old_value(kind, c));
    all.extend(old.map(|v| if kind == "photos" { photo(v).unwrap_or_default() } else { v.to_string() }));
    all
}

fn now(kind: &str, n: &Node) -> Vec<String> {
    match kind {
        "authors" => n.comments().into_iter().map(|c| c.author).chain(n.changes.iter().map(|c| c.author.clone())).filter(|a| !a.is_empty()).collect(),
        "comments" => n.comments().into_iter().map(|c| c.text).collect(),
        "notes" => (!n.note.trim().is_empty()).then(|| n.note.clone()).into_iter().collect(),
        "owners" => n.attr(TASK_OWNER).map(String::from).into_iter().collect(),
        "reminders" => n.prop(P_REMIND).map(String::from).into_iter().collect(),
        "paths" => n.link.iter().filter(|l| local(l)).cloned().chain(n.image.iter().filter(|i| local_picture(i)).map(|i| i.to_string())).collect(),
        "photos" => pictures(n).filter_map(photo).collect(),
        "attachments" => crate::more::attachments(n).into_iter().map(|a| a.0).collect(),
        "hidden" => n.extra_attrs.iter().filter(|(k, v)| hidden_attr(k) && !v.is_empty()).map(|(k, v)| if k == P_IGNORE { v.clone() } else { format!("{k}: {v}") }).chain(n.raw_xml.iter().cloned()).collect(),
        _ => Vec::new(),
    }
}

fn setup(m: &Map) -> Option<PageSetup> {
    m.style.page.as_deref().map(PageSetup::decode)
}

/// Alles Gefundene in allen Seiten; Arten ohne Fund fehlen.
pub fn find(m: &Map) -> Vec<Found> {
    let pages = crate::compare::pages(m);
    KINDS
        .iter()
        .filter_map(|&(kind, name)| {
            let mut all: Vec<String> = Vec::new();
            for p in &pages {
                all.extend(p.preorder().into_iter().flat_map(|i| at_node(kind, &p.nodes[i])));
                if kind == "owners" {
                    all.extend(condition_owners(p));
                }
                if kind == "titleBlock" {
                    all.extend(setup(p).map(|s| sheet_texts(&s)).unwrap_or_default());
                }
            }
            if kind == "document" {
                let d = crate::props::DocProps::of(m);
                all.extend([d.author, d.company].into_iter().filter(|t| !t.is_empty()));
            }
            let count = all.len();
            let mut examples: Vec<String> = Vec::new();
            for t in all {
                let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if examples.len() < EXAMPLES && !examples.contains(&t) {
                    examples.push(t);
                }
            }
            (count > 0).then_some(Found { kind, name, count, examples })
        })
        .collect()
}

/// Wie [`find`], dazu der Name, der in der Datei selbst als letzter Verfasser steht.
pub fn find_in(s: &Session) -> Vec<Found> {
    let mut all = find(&s.map);
    let name = s.line.author();
    if !name.is_empty() {
        match all.iter_mut().find(|f| f.kind == KINDS[0].0) {
            Some(f) => {
                f.count += 1;
                if f.examples.len() < EXAMPLES && !f.examples.iter().any(|e| e == name) {
                    f.examples.push(name.into());
                }
            }
            None => all.insert(0, Found { kind: KINDS[0].0, name: KINDS[0].1, count: 1, examples: vec![name.into()] }),
        }
    }
    all
}

fn clean_node(n: &mut Node, kinds: &[String]) {
    let on = |k: &str| kinds.iter().any(|x| x == k);
    n.changes.retain(|c| !kinds.iter().any(|k| old_value(k, c).is_some()));
    if on("authors") {
        n.changes.iter_mut().for_each(|c| c.author.clear());
    }
    if on("comments") {
        n.attributes.retain(|(k, _)| k != COMMENT);
    } else if on("authors") {
        let mut left: Vec<Comment> = n.comments();
        left.iter_mut().for_each(|c| c.author.clear());
        for (a, c) in n.attributes.iter_mut().filter(|(k, _)| k == COMMENT).zip(left) {
            a.1 = c.encode();
        }
    }
    if on("notes") {
        n.note.clear();
    }
    if on("owners") {
        n.set_attr(TASK_OWNER, None);
    }
    if on("reminders") {
        n.set_prop(P_REMIND, None);
    }
    if on("paths") && n.link.as_deref().is_some_and(local) {
        n.link = None;
    }
    // das Bild selbst bleibt und liegt danach in der Datei; fehlt es, bleibt nur sein Name
    if let Some(i) = n.image.as_deref().filter(|i| on("paths") && local_picture(i)) {
        let file = match resolve(i, None) {
            Some(LinkTarget::File(p)) => p,
            _ => i.into(),
        };
        let name = || i.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        n.image = Some(crate::media::embed_file(&file).unwrap_or_else(|_| name()).into());
    }
    if on("photos") {
        if let Some(bare) = n.image.as_deref().and_then(crate::media::clean_uri) {
            n.image = Some(bare.into());
        }
        for (_, v) in &mut n.extra_attrs {
            if let Some(bare) = crate::media::clean_uri(v) {
                *v = bare;
            }
        }
    }
    if on("attachments") {
        n.set_prop(P_ATTACH, None);
    }
    if on("hidden") {
        n.extra_attrs.retain(|(k, _)| !hidden_attr(k));
        n.raw_xml.clear();
    }
}

fn clean(m: &mut Map, kinds: &[String]) {
    for n in m.nodes.iter_mut() {
        clean_node(n, kinds);
    }
    if kinds.iter().any(|k| k == "owners") {
        let root = m.root;
        for key in CONDITIONS {
            let Some(mut v) = m.nodes[root].prop(key).and_then(|t| serde_json::from_str::<Json>(t).ok()) else { continue };
            let mut gone = Vec::new();
            take_owners(&mut v, &mut gone);
            if !gone.is_empty() {
                m.nodes[root].set_prop(key, Some(&v.to_string()));
            }
        }
    }
    if kinds.iter().any(|k| k == "document") && crate::props::get(m, crate::props::P_DOC).is_some() {
        let mut d = crate::props::DocProps::of(m);
        (d.author, d.company) = Default::default();
        d.put(m);
    }
    if kinds.iter().any(|k| k == "titleBlock") {
        if let Some(mut s) = setup(m) {
            clear_sheet(&mut s);
            m.style.page = Some(s.encode());
        }
    }
    for p in &mut m.pages {
        clean(&mut p.map, kinds);
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.personal", "Persönliche Angaben suchen", ["Datei", "Informationen"], None, "{} – was vor dem Weitergeben auffällt, in allen Seiten: {found: [{kind, name, count, examples}]}", always, |s, _| {
            Ok(json!({"found": find_in(s).iter().map(|f| json!({"kind": f.kind, "name": f.name, "count": f.count, "examples": f.examples})).collect::<Vec<_>>()}))
        }),
        cmd!("file.removePersonal", "Persönliche Angaben entfernen", ["Datei", "Informationen"], None, "{kinds?: [authors|comments|notes|owners|reminders|document|titleBlock|paths|photos|attachments|hidden] (Standard: alle außer comments und notes)} – in allen Seiten entfernen; liefert {removed: Anzahl}", always, |s, p| {
            let kinds: Vec<String> = match p.get("kinds").and_then(Json::as_array) {
                Some(l) => l.iter().filter_map(|k| k.as_str().map(String::from)).collect(),
                None => KINDS.iter().map(|k| k.0.to_string()).filter(|k| k != "comments" && k != "notes").collect(),
            };
            if let Some(k) = kinds.iter().find(|k| !KINDS.iter().any(|x| x.0 == **k)) {
                return Err(format!("unbekannte Art „{k}“"));
            }
            let removed: usize = find_in(s).iter().filter(|f| kinds.iter().any(|k| k == f.kind)).map(|f| f.count).sum();
            clean(&mut s.map, &kinds);
            if kinds.iter().any(|k| k == "authors") {
                s.dirty |= !s.line.author().is_empty();
                s.line.forget_name();
            }
            Ok(json!({"removed": removed}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Session {
        let mut s = Session::new(Map::new("Plan"));
        let mut run = |id: &str, p: Json| s.execute(id, p).unwrap();
        run("node.addChild", json!({"path": "", "text": "A"}));
        run("node.comment", json!({"path": "0", "text": "Stimmt das?", "author": "Kim Berger"}));
        run("node.set", json!({"path": "0", "note": "geheim"}));
        run("node.set", json!({"path": "0", "link": "/Users/kim/Plan.pdf"}));
        run("page.add", json!({"title": "Zwei"}));
        run("node.comment", json!({"path": "", "text": "Auch hier", "author": "Alex"}));
        s
    }

    fn kinds(s: &Session) -> Vec<(&'static str, usize)> {
        find(&s.map).iter().map(|f| (f.kind, f.count)).collect()
    }

    #[test]
    fn all_pages_are_searched_and_cleaned() {
        let mut s = sample();
        assert_eq!(kinds(&s), [("authors", 2), ("comments", 2), ("notes", 1), ("paths", 1)]);
        let r = s.execute("file.removePersonal", json!({})).unwrap();
        assert_eq!(r["removed"], 3);
        // Text der Kommentare und Notizen bleiben ohne ausdrücklichen Wunsch
        assert_eq!(kinds(&s), [("comments", 2), ("notes", 1)]);
        s.execute("file.removePersonal", json!({"kinds": ["comments", "notes"]})).unwrap();
        assert!(find(&s.map).is_empty());
        s.execute("edit.undo", json!({})).unwrap();
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(kinds(&s).len(), 4);
        assert!(s.execute("file.removePersonal", json!({"kinds": ["x"]})).is_err());
    }

    /// Auch der Pfad eines verknüpften Bilds nennt den Rechner; das Bild soll dabei nicht verloren gehen.
    #[test]
    fn linked_pictures_move_into_the_file() {
        let f = std::env::temp_dir().join(format!("mindfrei-bildpfad-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255])).save(&f).unwrap();
        let mut s = Session::new(Map::new("Plan"));
        for (i, image) in [f.display().to_string(), "/Users/kim/weg.png".into(), "bild.png".into(), "clip:star".into()].into_iter().enumerate() {
            s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap();
            let id = s.resolve_path(&i.to_string()).unwrap();
            s.map.nodes[id].image = Some(image.into());
        }
        assert_eq!(kinds(&s), [("paths", 2)]);
        s.execute("file.removePersonal", json!({})).unwrap();
        assert!(find(&s.map).is_empty());
        let image = |i: usize| s.map.nodes[s.resolve_path(&i.to_string()).unwrap()].image.as_deref().unwrap().to_string();
        assert!(crate::media::is_embedded(&image(0)));
        assert_eq!([image(1), image(2), image(3)], ["weg.png", "bild.png", "clip:star"]);
        std::fs::remove_file(f).unwrap();
    }

    /// Mindmaps aus früheren Versionen enthalten Fotos noch mit Aufnahmeort.
    #[test]
    fn photos_forget_where_they_were_taken() {
        let old = format!("data:image/jpeg;base64,{}", crate::media::base64_encode(&crate::media::photo()));
        let mut s = Session::new(Map::new("Plan"));
        let root = s.map.root;
        s.map.nodes[root].image = Some(old.clone().into());
        s.map.nodes[root].set_prop(crate::model::P_BG_IMAGE, Some(&old));
        assert_eq!(kinds(&s), [("photos", 2)]);
        assert_eq!(find(&s.map)[0].examples, ["JPEG"]);
        s.execute("file.removePersonal", json!({})).unwrap();
        assert!(find(&s.map).is_empty() && s.map.nodes[root].image.as_deref().is_some_and(|i| i.len() > 200 && i.len() < old.len()));
        // neu eingefügt kommen sie gar nicht erst mit
        let new = crate::media::embed_bytes(&crate::media::photo()).unwrap();
        assert!(crate::media::clean_uri(&new).is_none());
    }

    #[test]
    fn open_changes_give_nothing_away() {
        let mut s = Session::new(Map::new("Plan"));
        s.author = "Kim Berger".into();
        s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap();
        s.execute("node.set", json!({"path": "0", "note": "geheim"})).unwrap();
        s.execute("track.set", json!({"on": true})).unwrap();
        s.execute("node.set", json!({"path": "0", "note": ""})).unwrap();
        s.execute("node.set", json!({"path": "0", "newText": "B", "link": "/Users/kim/Plan.pdf"})).unwrap();
        assert_eq!(kinds(&s), [("authors", 3), ("notes", 1), ("paths", 1)]);
        s.execute("file.removePersonal", json!({"kinds": ["authors", "notes", "paths"]})).unwrap();
        // das Entfernen selbst hinterlässt keine Spur, die Textänderung bleibt ohne Namen
        assert!(find(&s.map).is_empty(), "{:?}", find(&s.map));
        assert!(s.map.tracking() && s.map.changes().iter().any(|e| e.change.old_text() == Some("A")));
    }

    /// Auch der Name am Kopf der Datei geht, und späteres Speichern bringt ihn nicht zurück.
    #[test]
    fn the_file_forgets_who_saved_it() {
        let f = std::env::temp_dir().join(format!("mindfrei-namenlos-{}.mm", std::process::id()));
        let mut s = Session::new(Map::new("Plan"));
        s.author = "Kim Berger".into();
        s.save_to(f.clone()).unwrap();
        let named = |f: &std::path::Path| std::fs::read_to_string(f).unwrap().contains("Kim Berger");
        assert!(named(&f) && find_in(&s)[0].examples == ["Kim Berger"]);
        s.execute("file.removePersonal", json!({})).unwrap();
        assert!(s.dirty && find_in(&s).is_empty());
        s.save_to(f.clone()).unwrap();
        assert!(!named(&f));
        let mut s = Session::open(&f).unwrap();
        s.author = "Kim Berger".into();
        s.execute("node.addMain", json!({"text": "Neu"})).unwrap();
        s.save_to(f.clone()).unwrap();
        assert!(!named(&f));
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn names_in_document_properties_and_filters_count_too() {
        let mut s = sample();
        s.execute("file.properties", json!({"author": "Kim Berger", "subject": "Bau"})).unwrap();
        s.execute("page.switch", json!({"index": 0})).unwrap();
        s.execute("filter.set", json!({"owners": ["Kim"], "tags": ["A"]})).unwrap();
        assert!(kinds(&s).contains(&("document", 1)) && kinds(&s).contains(&("owners", 1)));
        s.execute("file.removePersonal", json!({})).unwrap();
        assert_eq!(kinds(&s), [("comments", 2), ("notes", 1)]);
        let d = crate::props::DocProps::of(&s.map);
        assert_eq!((d.author.as_str(), d.subject.as_str()), ("", "Bau"));
        assert_eq!(crate::filter::of(&s.map).map(|c| c.tags), Some(vec!["A".to_string()]));
    }

    #[test]
    fn placeholders_and_relative_links_say_nothing() {
        let mut p = PageSetup::default();
        p.title_block.fields = vec![("Name".into(), "Kim".into()), ("Datum".into(), "{datum}".into())];
        p.header[0] = "Firma Berger".into();
        assert_eq!(sheet_texts(&p), ["Name: Kim", "Firma Berger"]);
        clear_sheet(&mut p);
        assert!(sheet_texts(&p).is_empty() && p.title_block.fields[1].1 == "{datum}");
        assert!(!local("Plan.pdf") && !local("https://mindfrei.app") && !local("#a1") && local("~/Plan.pdf") && local("C:\\Kim\\Plan.pdf"));
    }

    #[test]
    fn hidden_data_of_other_programs_goes() {
        let mut s = Session::new(Map::new("Plan"));
        let root = s.map.root;
        s.map.nodes[root].extra_attrs = vec![("CREATED".into(), "1700000000".into()), (P_IGNORE.into(), "Berger".into()), ("MINDFREI_SHAPE".into(), "oval".into())];
        assert_eq!(kinds(&s), [("hidden", 2)]);
        s.execute("file.removePersonal", json!({})).unwrap();
        assert_eq!(s.map.nodes[root].extra_attrs, [("MINDFREI_SHAPE".to_string(), "oval".to_string())]);
    }
}
