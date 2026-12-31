//! Zwischenablage: ganze Zweige, einzelne Themen, nur Text oder ein einzelner Inhalt
//! (Notiz, Bild, Tabelle …), und die Arten, sie wieder einzufügen.

use super::clip::{cut_subtree, outline_html, paste_clip_ids, subtree_ids};
use super::*;
use crate::model::{Node, COMMENT, P_BORDER, P_CAPS, P_FILL, P_HEIGHT, P_LETTER_SPACING, P_LINE, P_LINE_SPACING, P_GLOW, P_MOTIF, P_PADDING, P_SHADOW, P_SHADOW_LOOK, P_SHAPE, P_STRIKE, P_UNDERLINE, P_WIDTH, TASK_KEYS};

/// Ein einzelner Inhalt eines Themas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Note,
    Link,
    Image,
    Table,
    Formula,
    Icons,
    Tags,
    Task,
    Comments,
    Callout,
}

impl Part {
    /// Art, Kennung für Befehle, Name
    pub const ALL: [(Part, &'static str, &'static str); 10] = [
        (Part::Note, "note", "Notiz"),
        (Part::Link, "link", "Link"),
        (Part::Image, "image", "Bild"),
        (Part::Table, "table", "Tabelle"),
        (Part::Formula, "formula", "Formel"),
        (Part::Icons, "icons", "Symbole"),
        (Part::Tags, "tags", "Tags"),
        (Part::Task, "task", "Aufgabe"),
        (Part::Comments, "comments", "Kommentare"),
        (Part::Callout, "callout", "Callout"),
    ];

    pub fn parse(s: &str) -> Option<Part> {
        Part::ALL.iter().find(|p| p.1 == s).map(|p| p.0)
    }

    /// Text dieses Inhalts für andere Programme; `None`, wenn das Thema ihn nicht hat.
    pub fn text(self, n: &Node) -> Option<String> {
        let attrs = |keys: &[&str]| n.attributes.iter().filter(|(k, _)| keys.contains(&k.as_str())).map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        let t = match self {
            Part::Note => n.note.clone(),
            Part::Link => n.link.clone().unwrap_or_default(),
            // eingebettete Bilder sind kein Text: die Oberfläche legt das Bild selbst ab
            Part::Image => n.image.as_ref().map(|k| if k.starts_with("data:") { "Bild".to_string() } else { k.to_string() }).unwrap_or_default(),
            Part::Table => n.table.as_deref().map(crate::model::encode_table).unwrap_or_default(),
            Part::Formula => n.formula.clone().unwrap_or_default(),
            Part::Icons => n.icons.join(", "),
            Part::Tags => n.tags().join(", "),
            Part::Task => attrs(&TASK_KEYS),
            Part::Comments => n.comments().iter().map(crate::comments::Comment::encode).collect::<Vec<_>>().join("\n"),
            Part::Callout => n.callout.clone().unwrap_or_default(),
        };
        (!t.trim().is_empty()).then_some(t)
    }

    /// Überträgt den Inhalt von `src` auf `n`. Notiz und Kommentare kommen hinzu, alles andere
    /// ersetzt den bisherigen Inhalt dieser Art.
    fn apply(self, src: &Node, n: &mut Node) {
        match self {
            Part::Note if n.note.trim().is_empty() => n.note = src.note.clone(),
            Part::Note => n.note = format!("{}\n{}", n.note.trim_end(), src.note),
            Part::Link => n.link = src.link.clone(),
            Part::Image => {
                n.image = src.image.clone();
                // Größe, Lage, Korrekturen und Rahmen des Bilds stehen in eigenen Eigenschaften
                for k in [crate::imaging::P_IMG_SCALE, crate::imaging::P_IMG_POS, crate::imaging::P_IMG_FX, crate::imaging::P_IMG_FRAME, crate::imaging::P_IMG_ALT] {
                    n.set_prop(k, src.prop(k));
                }
            }
            Part::Table => {
                n.table = src.table.clone();
                n.set_prop(crate::table::P_TABLE_FMT, src.prop(crate::table::P_TABLE_FMT));
            }
            Part::Formula => n.formula = src.formula.clone(),
            Part::Icons => n.icons = src.icons.clone(),
            Part::Tags => n.set_attr(TAGS, src.attr(TAGS)),
            Part::Task => TASK_KEYS.iter().for_each(|k| n.set_attr(k, src.attr(k))),
            Part::Comments => n.attributes.extend(src.attributes.iter().filter(|(k, _)| k == COMMENT).cloned()),
            Part::Callout => {
                n.callout = src.callout.clone();
                n.set_prop(crate::textfmt::P_CALLOUT_FMT, src.prop(crate::textfmt::P_CALLOUT_FMT));
            }
        }
    }
}

/// Beziehung zwischen zwei kopierten Ästen: je Ende der Ast und das Thema darin.
type CrossArrow = (Arrow, (usize, NodeId), (usize, NodeId));

/// Inhalt der Zwischenablage.
#[derive(Clone, Debug, Default)]
pub struct Clipboard {
    /// ein Teilbaum je kopiertem Thema
    pub clips: Vec<Clip>,
    /// Beziehungen zwischen verschiedenen Teilbäumen: (Teilbaum, Punkt darin) für Anfang und Ende
    cross: Vec<CrossArrow>,
    /// nur dieser Inhalt: Einfügen überträgt ihn auf das Zielthema
    pub part: Option<Part>,
}

/// Wie eigene Themen eingefügt werden.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PasteAs {
    /// alles behalten
    All,
    /// Inhalte behalten, Aussehen vom Ziel
    Target,
    /// nur die Texte
    Text,
    /// nur das Thema, ohne Unterpunkte
    Topic,
}

impl PasteAs {
    fn parse(s: &str) -> Result<PasteAs> {
        Ok(match s {
            "all" => PasteAs::All,
            "target" => PasteAs::Target,
            "text" => PasteAs::Text,
            "topic" => PasteAs::Topic,
            _ => return Err(format!("unbekannte Art „{s}“ (all, target, text, topic)")),
        })
    }

    fn convert(self, clip: &Clip) -> Clip {
        match self {
            PasteAs::All => clip.clone(),
            PasteAs::Text => Clip::copy(plain(&clip.map)),
            PasteAs::Topic => Clip::copy(single(&clip.map)),
            PasteAs::Target => {
                let mut c = clip.clone();
                c.map.nodes.iter_mut().for_each(clear_look);
                c
            }
        }
    }
}

/// Dieselbe Gliederung nur mit den Texten.
fn plain(map: &Map) -> Map {
    let mut out = Map::new("");
    out.root = map.root;
    out.nodes = map.nodes.iter().map(|n| Node { parent: n.parent, children: n.children.clone(), alive: n.alive, ..Node::new(n.text.clone()) }).collect();
    out
}

/// Nur das oberste Thema, ohne Unterpunkte.
fn single(map: &Map) -> Map {
    let mut out = Map::new("");
    out.nodes[0] = Node { children: Vec::new(), parent: None, folded: false, boundary: None, summary: None, ..map.nodes[map.root].clone() };
    out
}

/// Eigenes Aussehen und eigene Lage entfernen; Inhalte bleiben.
fn clear_look(n: &mut Node) {
    (n.background, n.color, n.text_color, n.font, n.align) = (None, None, None, None, None);
    (n.font_scale, n.offset, n.bend, n.free) = (None, None, None, None);
    (n.bold, n.italic, n.underline, n.strike) = (false, false, false, false);
    for k in [P_SHAPE, P_MOTIF, P_BORDER, P_FILL, P_LINE, P_SHADOW, P_SHADOW_LOOK, P_GLOW, P_PADDING, P_WIDTH, P_HEIGHT, P_LINE_SPACING, P_UNDERLINE, P_STRIKE, P_CAPS, P_LETTER_SPACING] {
        n.set_prop(k, None);
    }
}

/// Punkte aus `ids`, sonst das Ziel; nur die obersten, in Lesereihenfolge.
fn sources(s: &Session, p: &Json) -> Result<Vec<NodeId>> {
    let ids = crate::more::ids_param(s, p)?;
    if ids.is_empty() {
        return Err("`ids` ist leer".into());
    }
    let set: std::collections::HashSet<NodeId> = ids.into_iter().collect();
    let below = |id: NodeId| {
        let mut up = s.map.nodes[id].parent;
        while let Some(x) = up {
            if set.contains(&x) {
                return true;
            }
            up = s.map.nodes[x].parent;
        }
        false
    };
    Ok(s.map.preorder().into_iter().filter(|&i| set.contains(&i) && !below(i)).collect())
}

/// Antwort auf Kopieren und Ausschneiden, auf Wunsch (`html`) auch als Liste in HTML.
fn copied(text: String, clips: &[Clip], p: &Json) -> Json {
    let mut v = json!({"text": text, "count": clips.len()});
    if p.get("html").and_then(Json::as_bool) == Some(true) {
        if let Some(h) = outline_html(clips) {
            v["html"] = json!(h);
        }
    }
    v
}

/// Beziehungen zwischen verschiedenen der Teilbäume `ids`.
fn cross_arrows(map: &Map, ids: &[NodeId]) -> Vec<CrossArrow> {
    if ids.len() < 2 || map.arrows.is_empty() {
        return Vec::new();
    }
    let maps: Vec<Vec<Option<NodeId>>> = ids.iter().map(|&i| subtree_ids(map, i).1).collect();
    let at = |n: NodeId| maps.iter().enumerate().find_map(|(k, m)| m.get(n).copied().flatten().map(|x| (k, x)));
    map.arrows.iter().filter_map(|a| at(a.from).zip(at(a.to)).filter(|(f, t)| f.0 != t.0).map(|(f, t)| (a.clone(), f, t))).collect()
}

fn paste_board(map: &mut Map, parent: NodeId, board: &Clipboard, how: PasteAs) -> NodeId {
    let mut placed = Vec::with_capacity(board.clips.len());
    let mut last = parent;
    for c in &board.clips {
        let c = how.convert(c);
        let ids = paste_clip_ids(map, parent, &c, None);
        last = ids.get(c.map.root).copied().unwrap_or(last);
        placed.push(ids);
    }
    if matches!(how, PasteAs::All | PasteAs::Target) {
        for (a, f, t) in &board.cross {
            let at = |(k, n): (usize, NodeId)| placed.get(k).and_then(|m| m.get(n)).copied().filter(|&x| x < map.nodes.len());
            if let (Some(from), Some(to)) = (at(*f), at(*t)) {
                if !map.arrows.iter().any(|x| x.from == from && x.to == to) {
                    map.arrows.push(Arrow { from, to, ..a.clone() });
                }
            }
        }
    }
    last
}

/// Versatz der Kopie eines freien Themas
const COPY_STEP: f32 = 28.0;

/// Wohin neue Punkte kommen: unter das Ziel oder mit `behind: true` direkt dahinter.
pub(crate) struct Spot {
    pub parent: NodeId,
    after: Option<NodeId>,
    /// so viele Unterpunkte hatte `parent` vorher
    had: usize,
}

impl Spot {
    pub(crate) fn of(map: &Map, target: NodeId, p: &Json) -> Spot {
        let behind = p.get("behind").and_then(Json::as_bool) == Some(true);
        // neben dem zentralen Thema ist kein Platz
        let up = map.nodes[target].parent.filter(|_| behind);
        let parent = up.unwrap_or(target);
        Spot { parent, after: up.map(|_| target), had: map.nodes[parent].children.len() }
    }

    /// Nach dem Anhängen: aufklappen und an den Platz stellen.
    pub(crate) fn settle(&self, map: &mut Map) {
        let n = &mut map.nodes[self.parent];
        n.folded = false;
        let new = n.children.split_off(self.had.min(n.children.len()));
        let Some(after) = self.after else {
            // die Kopie eines freien Themas läge sonst genau auf dem Original
            for id in new {
                let taken: Vec<_> = map.nodes[self.parent].children.iter().filter_map(|&c| map.nodes[c].free).collect();
                // mehr Schritte als belegte Plätze braucht es nie
                for _ in &taken {
                    if let Some((x, y)) = map.nodes[id].free.filter(|at| taken.contains(at)) {
                        map.nodes[id].free = Some((x + COPY_STEP, y + COPY_STEP));
                    }
                }
                map.nodes[self.parent].children.push(id);
            }
            return;
        };
        let at = n.children.iter().position(|&c| c == after).map_or(n.children.len(), |i| i + 1);
        n.children.splice(at..at, new.iter().copied());
        // hinter dem Ziel stehen sie in der Reihe, nicht frei auf der Fläche
        for id in new {
            map.nodes[id].free = None;
        }
    }
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "edit.copy", "Kopieren", ["Start", "Zwischenablage"], Some("Cmd+C"), "{id|path?, ids?: [id|path] (mehrere Themen), what?: all|topic|text|note|link|image|table|formula|icons|tags|task|comments|callout} – all: mit Unterpunkten (Standard), topic: ohne Unterpunkte, text: nur die Texte, sonst nur dieser Inhalt des Themas; html?: true gibt die Gliederung zusätzlich als verschachtelte Liste in HTML zurück", always, |s, p| {
            let ids = sources(s, p)?;
            let what = str_param(p, "what").unwrap_or("all");
            if let Some(part) = Part::parse(what) {
                let id = s.target(p)?;
                let n = &s.map.nodes[id];
                let text = part.text(n).ok_or("das Thema hat diesen Inhalt nicht")?;
                let mut v = json!({"text": text});
                if let (Part::Image, Some(k)) = (part, &n.image) {
                    v["image"] = json!(k);
                }
                s.clipboard = Some(Clipboard { clips: vec![Clip::copy(single(&subtree(&s.map, id)))], cross: Vec::new(), part: Some(part) });
                return Ok(v);
            }
            let how = match what {
                "all" => PasteAs::All,
                "topic" => PasteAs::Topic,
                "text" => PasteAs::Text,
                _ => return Err(format!("unbekannter Inhalt „{what}“")),
            };
            let clips: Vec<Clip> = ids.iter().map(|&i| how.convert(&Clip::copy(subtree(&s.map, i)))).collect();
            let text: String = clips.iter().map(|c| outline_text(&c.map, c.map.root)).collect();
            let cross = if how == PasteAs::All { cross_arrows(&s.map, &ids) } else { Vec::new() };
            let v = copied(text, &clips, p);
            s.clipboard = Some(Clipboard { clips, cross, part: None });
            Ok(v)
        }),
        cmd!("edit.cut", "Ausschneiden", ["Start", "Zwischenablage"], Some("Cmd+X"), "{id|path?, ids?: [id|path] (mehrere Themen), html?: true (Gliederung zusätzlich als Liste in HTML)}", not_root, |s, p| {
            let ids = sources(s, p)?;
            if ids.contains(&s.map.root) {
                return Err("das zentrale Thema kann nicht ausgeschnitten werden".into());
            }
            if ids.iter().any(|&i| crate::more::locked_in(&s.map, i, true)) {
                return Err(LOCKED.into());
            }
            let text: String = ids.iter().map(|&i| outline_text(&s.map, i)).collect();
            let cross = cross_arrows(&s.map, &ids);
            let mut clips = Vec::with_capacity(ids.len());
            for id in ids {
                let (clip, next) = cut_subtree(&mut s.map, id).ok_or("kein Elternpunkt")?;
                clips.push(clip);
                s.sel = next;
            }
            let v = copied(text, &clips, p);
            s.clipboard = Some(Clipboard { clips, cross, part: None });
            Ok(v)
        }),
        cmd!("edit.paste", "Einfügen", ["Start", "Zwischenablage"], Some("Cmd+V"), "{id|path?: Ziel, behind?: bool (hinter das Ziel statt darunter), as?: all|target|text|topic (all: alles behalten, target: Aussehen vom Ziel, text: nur Text, topic: ohne Unterpunkte)} – kopierte Themen; oder {text: Gliederung, as?: \"outline\"|\"one\"|\"table\" (one: ganzer Text als ein Punkt, table: kopierte Zellen als Tabelle), links?: bool (Webadressen und E-Mail-Adressen werden Links, Standard true), html?: derselbe Inhalt als HTML, seine Listen und Überschriften geben die Ebenen vor, format?: bool (Fett, Farbe, Schrift und Größe aus dem HTML, wenn die ganze Zeile oder Zelle so ist, bei Tabellen auch Füllung, Ausrichtung und verbundene Zellen, Standard true)}", always, |s, p| {
            let target = s.target(p)?;
            let spot = Spot::of(&s.map, target, p);
            let parent = spot.parent;
            let how = str_param(p, "as");
            let Some(t) = str_param(p, "text") else {
                let how = PasteAs::parse(how.unwrap_or("all"))?;
                let board = s.clipboard.clone().filter(|b| !b.clips.is_empty()).ok_or("nichts zum Einfügen")?;
                if let Some(part) = board.part {
                    // ein einzelner Inhalt (Notiz, Bild …) gehört immer in das Ziel selbst
                    if s.map.nodes[target].locked() {
                        return Err(LOCKED.into());
                    }
                    let src = &board.clips[0].map;
                    part.apply(&src.nodes[src.root], &mut s.map.nodes[target]);
                    s.sel = target;
                    return Ok(json!({"inserted": 1, "id": target, "part": Part::ALL.iter().find(|x| x.0 == part).map(|x| x.1)}));
                }
                let last = paste_board(&mut s.map, parent, &board, how);
                spot.settle(&mut s.map);
                s.sel = last;
                return Ok(json!({"inserted": board.clips.len(), "id": last}));
            };
            let mut subs: Vec<Map> = match how {
                Some("table") => {
                    let mut m = Map::new("");
                    let format = p.get("format").and_then(Json::as_bool).unwrap_or(true);
                    lists::cells::pasted_table(t, str_param(p, "html"), format)?.store(&mut m.nodes[0]);
                    vec![m]
                }
                Some("one") if t.trim().is_empty() => Vec::new(),
                Some("one") => vec![Map::new(t.trim())],
                _ => str_param(p, "html").map_or_else(|| parse_outline(t), |html| lists::grow_html(t, html, p.get("format").and_then(Json::as_bool).unwrap_or(true))),
            };
            if subs.is_empty() {
                return Err("nichts zum Einfügen".into());
            }
            if p.get("links").and_then(Json::as_bool).unwrap_or(true) {
                for n in subs.iter_mut().flat_map(|m| m.nodes.iter_mut()).filter(|n| n.link.is_none()) {
                    n.link = crate::links::pasted_link(&n.text).map(String::from);
                }
            }
            let mut last = parent;
            for sub in &subs {
                last = graft(&mut s.map, parent, sub, None);
            }
            spot.settle(&mut s.map);
            s.sel = last;
            Ok(json!({"inserted": subs.len(), "id": last}))
        }),
        cmd!("edit.pasteImage", "Bild aus der Zwischenablage", ["Start", "Zwischenablage"], None, "{id|path?: Ziel, file: Bilddatei oder data:-Adresse, child?: bool} – Bild in das Thema (hat es schon eins oder mit child: in einen neuen Unterpunkt)", always, |s, p| {
            let target = s.target(p)?;
            let file = str_param(p, "file").filter(|f| !f.is_empty()).ok_or("`file` fehlt")?;
            let key = if file.starts_with("data:") { file.to_string() } else { embed_image(s, file)? };
            let child = p.get("child").and_then(Json::as_bool).unwrap_or(false) || s.map.nodes[target].image.is_some();
            if !child && s.map.nodes[target].locked() {
                return Err(LOCKED.into());
            }
            let id = if child { s.map.add_child(target, "") } else { target };
            s.map.nodes[id].image = Some(key.into());
            if child {
                s.map.nodes[target].folded = false;
            }
            s.sel = id;
            Ok(json!({"id": id}))
        }),
    ]
}
