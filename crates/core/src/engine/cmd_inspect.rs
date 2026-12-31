//! Abfragen: ein Punkt mit allen Eigenschaften, Beziehungen, Gestaltung, Vorlagen und Symbole.
//! Die Namen sind dieselben wie bei den Befehlen, die sie setzen.

use super::*;
use crate::model::{Node, COMMENT, ICON_GROUPS, P_BG_IMAGE, P_BORDER, P_FILL, P_GLOW, P_HEIGHT, P_LINE, P_LINE_SPACING, P_MILESTONE, P_MOTIF, P_PADDING, P_REMIND, P_SHADOW, P_SHADOW_LOOK, P_SHAPE, P_WIDTH, TASK_KEYS};
use serde_json::Map as Object;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.map", "Map lesen", [], None, "{id|path?: Teilbaum} – Baum mit allen Eigenschaften der Punkte (nur was gesetzt ist); Beziehungen: inspect.arrows, Gestaltung: inspect.style", always, |s, p| {
            let id = if p.get("id").is_some() || p.get("path").is_some() { s.target(p)? } else { s.map.root };
            Ok(s.node_json(id, true))
        }),
        cmd!(query "inspect.node", "Punkt lesen", [], None, "{id|path|find?} – alle Eigenschaften des Punkts (nur was gesetzt ist) samt seinen Beziehungen", always, |s, p| {
            let id = s.target(p)?;
            let mut v = s.node_json(id, false);
            let rel: Vec<Json> = s.map.arrows.iter().enumerate().filter(|(_, a)| a.from == id || a.to == id).map(|(i, a)| arrow_json(s, i, a)).collect();
            if !rel.is_empty() {
                v["arrows"] = json!(rel);
            }
            Ok(v)
        }),
        cmd!(query "inspect.lastEdits", "Letzte Bearbeitungen", [], None, "{max?: Zahl der Stellen (Standard 3)} – Punkte, an denen zuletzt etwas geändert wurde, neueste Stelle zuerst: {page (0-basiert), id, text}", always, |s, p| {
            let max = p.get("max").and_then(Json::as_u64).map_or(3, |n| n.clamp(1, 100) as usize);
            let (page, list) = s.last_places(max);
            let text = |i: NodeId| s.map.page(page).map(|m| m.nodes[i].text.clone());
            Ok(json!(list.into_iter().map(|i| json!({"page": page, "id": i, "text": text(i)})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.arrows", "Beziehungen auflisten", [], None, "{} – alle Beziehungen der Seite mit index (für arrow.set, arrow.style, arrow.remove), Anfang, Ende, Beschriftung und Aussehen", always, |s, _| {
            Ok(json!(s.map.arrows.iter().enumerate().map(|(i, a)| arrow_json(s, i, a)).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.style", "Gestaltung lesen", [], None, "{} – Anordnung, Design, Farben, Linien und Hintergrund der Map (Namen wie bei style.set und style.canvas); Papier: inspect.page, Raster: inspect.grid", always, |s, _| {
            Ok(style_json(&s.map))
        }),
        cmd!(query "inspect.templates", "Vorlagen", [], None, "{} – alle Vorlagen mit Nummer (für file.new template), dahinter die eigenen mit ihrem Namen (für file.new own)", always, |_, _| {
            Ok(json!(crate::templates::TEMPLATES.iter().enumerate().map(|(i, t)| json!({"template": i, "name": t.name, "description": t.desc, "category": t.category})).chain(crate::templates::own::list().into_iter().map(|t| json!({"own": t.name, "name": t.name, "category": "Eigene"}))).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.log", "Protokoll lesen", [], None, "{file?, level?: \"error\"|\"warn\"|\"info\"|\"debug\", action?, before?, query?, context?, since?, limit?, summary?} – Logdatei des Entwicklermodus, ohne file die neueste; summary: true zuerst nehmen (gleiche Probleme zusammengefasst, langsame Stellen, Tempo je Minute); level: diese Stufe und schlimmere, action: nur die Handlung #n, before: auch so viele Handlungen davor (Weg zum Fehler), context: Zeilen rund um jeden Treffer, since: ab diesem Zeitpunkt wie in den Zeilen, limit: letzte Treffer (Standard 200)", has_log, |_, p| {
            crate::logs::read(&crate::logs::folder().ok_or(crate::logs::NONE)?, p)
        }),
        #[cfg(not(target_arch = "wasm32"))]
        cmd!(query "inspect.logArchive", "Protokolle packen", [], None, "{path?} – alle Protokolle und Absturzberichte in eine Zip-Datei, ohne path in den Ordner der Protokolle", has_log, |_, p| {
            let to = p.get("path").and_then(Json::as_str).filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
            let done = crate::logs::pack(&crate::logs::folder().ok_or(crate::logs::NONE)?, &crate::logs::crash_reports(), to.as_deref())?;
            Ok(json!({"path": done.path.to_string_lossy(), "files": done.files, "left_out": done.left_out, "bytes": done.bytes}))
        }),
        cmd!(query "inspect.version", "Version", [], None, "{} – Version, Buildnummer und Commit", always, |_, _| {
            Ok(json!({"version": crate::build::VERSION, "build": crate::build::NUMBER, "commit": crate::build::COMMIT}))
        }),
        cmd!(query "inspect.icons", "Symbole auflisten", [], None, "{} – alle Symbole nach Gruppen (für node.icon); exclusive: ein Punkt trägt höchstens eins der Gruppe", always, |_, _| {
            Ok(json!(ICON_GROUPS.iter().map(|g| json!({"group": g.title, "exclusive": g.exclusive, "icons": g.icons.iter().map(|(n, l)| json!({"icon": n, "label": l})).collect::<Vec<_>>()})).collect::<Vec<_>>()))
        }),
    ]
}

/// Hat der Entwicklermodus schon etwas mitgeschrieben?
fn has_log(_: &Session, _: NodeId) -> Result<()> {
    let any = crate::logs::folder().is_some_and(|d| !crate::logs::list(&d).is_empty());
    any.then_some(()).ok_or_else(|| crate::logs::NONE.into())
}

/// Gespeicherte Angabe „a=1;b=true“ als Objekt mit Zahlen und Wahrheitswerten.
fn kv_json(v: Option<&str>) -> Option<Json> {
    let o: Object<String, Json> = crate::more::kv(v)
        .iter()
        .map(|(k, v)| {
            let j = match v.as_str() {
                "true" => json!(true),
                "false" => json!(false),
                t => t.parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| json!(t), |x| json!(x)),
            };
            (k.to_string(), j)
        })
        .collect();
    (!o.is_empty()).then_some(Json::Object(o))
}

/// Eingebettete Bilder nur beschreiben: der Inhalt wäre für eine Antwort viel zu lang.
fn image_name(img: &str) -> String {
    match crate::media::data_uri_bytes(img) {
        Some((b, mime)) => format!("eingebettet ({mime}, {} KB)", b.len().div_ceil(1024)),
        None => img.to_string(),
    }
}

fn points(b: &[(f32, f32); 2]) -> Json {
    json!(b.map(|(x, y)| [x, y]))
}

fn arrow_json(s: &Session, index: usize, a: &Arrow) -> Json {
    let l = crate::look::ArrowLook::of(a);
    let end = |id: NodeId| json!({"id": id, "path": s.path_of(id), "text": s.map.nodes.get(id).map_or("", |n| n.text.as_str())});
    let shape = match l.shape {
        crate::look::LineShape::Curve => "curve",
        crate::look::LineShape::Straight => "straight",
        crate::look::LineShape::Elbow => "elbow",
    };
    json!({
        "index": index, "from": end(a.from), "to": end(a.to), "label": a.label, "color": a.color, "bend": a.bend.as_ref().map(points),
        "shape": shape, "dash": l.dash.id(), "start": l.start, "end": l.end, "width": l.width, "labelAt": l.label_at, "mid": l.mid, "back": l.back, "labelFormat": l.text.json(crate::textfmt::ARROW_PT),
    })
}

fn style_json(map: &Map) -> Json {
    let st = &map.style;
    let (x, y) = map.shift();
    json!({
        "layout": st.layout.id(), "direction": st.layout.direction().map(|d| d.id()), "shape": st.shape.id(), "mainShape": st.main_shape.map(|m| m.id()), "line": st.line.id(),
        "design": st.design.and_then(crate::edraw::design).map(|d| d.name), "palette": st.palette.and_then(crate::edraw::palette).map(|p| p.name),
        "theme": st.theme, "font": st.font, "spacing": st.spacing, "numbering": st.numbering, "rainbow": st.rainbow, "coloredLines": st.colored_lines,
        "watermark": st.watermark, "watermarkLook": st.watermark.as_ref().map(|_| st.watermark_look.json()), "grid": st.grid, "background": st.background, "gradient": st.gradient, "texture": st.texture,
        "handDrawn": st.hand_drawn, "fill": st.sketch_fill, "image": map.nodes[map.root].prop(P_BG_IMAGE).map(image_name), "shift": {"x": x, "y": y},
    })
}

fn font_json(n: &Node, depth: usize) -> Option<Json> {
    let mut o = Object::new();
    if let Some(f) = &n.font {
        o.insert("family".into(), json!(f));
    }
    if let Some(k) = n.font_scale {
        o.insert("scale".into(), json!(k));
        o.insert("size".into(), json!((k * crate::model::base_font_size(depth) * 10.0).round() / 10.0));
    }
    if n.italic {
        o.insert("italic".into(), json!(true));
    }
    if n.strike {
        o.insert("strike".into(), crate::look::strike_json(crate::look::strike(n)));
    }
    if let Some(c) = crate::look::caps(n) {
        o.insert("caps".into(), json!(c.id()));
    }
    if n.underline {
        o.insert("underline".into(), crate::look::underline_json(crate::look::underline(n)));
    }
    let spacing = crate::look::letter_spacing(n);
    if spacing != 0.0 {
        o.insert("letterSpacing".into(), json!((f64::from(spacing) * 100.0).round() / 100.0));
    }
    for (k, v) in [("align", &n.align), ("color", &n.text_color)] {
        if let Some(v) = v {
            o.insert(k.into(), json!(v));
        }
    }
    (!o.is_empty()).then_some(Json::Object(o))
}

fn task_json(n: &Node) -> Option<Json> {
    let mut o = Object::new();
    for (k, a) in [("start", TASK_START), ("end", TASK_END), ("owner", TASK_OWNER), ("progress", TASK_PROGRESS)] {
        if let Some(v) = n.attr(a) {
            o.insert(k.into(), json!(v));
        }
    }
    if n.prop(P_MILESTONE) == Some("true") {
        o.insert("milestone".into(), json!(true));
    }
    (!o.is_empty()).then_some(Json::Object(o))
}

impl Session {
    /// Ein Punkt als JSON: Text und alles, was am Punkt eingestellt ist. `deep`: samt Unterpunkten.
    pub fn node_json(&self, id: NodeId, deep: bool) -> Json {
        let n = &self.map.nodes[id];
        let depth = self.map.depth(id);
        let mut o = Object::new();
        let mut put = |k: &str, v: Option<Json>| {
            if let Some(v) = v {
                o.insert(k.into(), v);
            }
        };
        let on = |b: bool| b.then_some(json!(true));
        let list = |empty: bool, v: Json| (!empty).then_some(v);
        put("id", Some(json!(id)));
        put("path", Some(json!(self.path_of(id))));
        put("text", Some(json!(n.text)));
        put("depth", Some(json!(depth)));
        put("note", (!n.note.is_empty()).then(|| json!(n.note)));
        put("link", n.link.as_ref().map(|l| json!(l)));
        put("bold", if n.bold { Some(json!(true)) } else { n.not_bold.then_some(json!(false)) });
        put("folded", on(n.folded));
        put("locked", on(n.locked()));
        put("background", n.background.as_ref().map(|c| json!(c)));
        put("color", n.color.as_ref().map(|c| json!(c)));
        put("font", font_json(n, depth));
        // Aussehen des Themas
        put("shape", n.prop(P_SHAPE).map(|v| json!(v)));
        put("motif", n.prop(P_MOTIF).map(|v| json!(v)));
        put("border", kv_json(n.prop(P_BORDER)));
        put("fill", kv_json(n.prop(P_FILL)));
        put("line", kv_json(n.prop(P_LINE)));
        put("shadow", on(n.prop(P_SHADOW) == Some("true")));
        put("shadowLook", kv_json(n.prop(P_SHADOW_LOOK)));
        put("glow", kv_json(n.prop(P_GLOW)));
        for (k, p) in [("width", P_WIDTH), ("height", P_HEIGHT), ("padding", P_PADDING), ("lineSpacing", P_LINE_SPACING)] {
            put(k, n.prop_f32(p).map(|v| json!(v)));
        }
        // Lage
        put("free", n.free.map(|(x, y)| json!({"x": x, "y": y})));
        put("offset", n.offset.map(|(x, y)| json!({"x": x, "y": y})));
        put("bend", n.bend.as_ref().map(points));
        put("side", (depth == 1).then(|| json!(if n.side == Side::Left { "left" } else { "right" })));
        // Inhalte
        put("icons", list(n.icons.is_empty(), json!(n.icons)));
        let tags = n.tags();
        put("tags", list(tags.is_empty(), json!(tags)));
        let comments: Vec<Json> = n.comments().into_iter().map(|c| json!({"author": c.author, "date": c.date, "text": c.text, "reply": c.reply, "resolved": c.resolved})).collect();
        put("comments", list(comments.is_empty(), json!(comments)));
        // offene Änderungen der Nachverfolgung, Einzelheiten: inspect.changes
        put("changed", list(n.changes.is_empty(), json!(n.changes.iter().map(|c| c.kind).collect::<Vec<_>>())));
        put("task", task_json(n));
        put("remind", n.prop(P_REMIND).map(|v| json!(v)));
        let own: Object<String, Json> = n.attributes.iter().filter(|(k, _)| k != TAGS && k != COMMENT && !TASK_KEYS.contains(&k.as_str())).map(|(k, v)| (k.clone(), json!(v))).collect();
        put("attributes", list(own.is_empty(), Json::Object(own)));
        let files: Vec<String> = crate::more::attachments(n).into_iter().map(|a| a.0).collect();
        let cites = crate::sources::cites(&self.map, id);
        put("cites", list(cites.is_empty(), json!(cites)));
        put("attachments", list(files.is_empty(), json!(files)));
        put("boundary", n.boundary.as_ref().map(|c| json!(c)));
        if let Some(t) = &n.summary {
            put("summary", Some(json!(t)));
            put("summaryFormat", Some(crate::textfmt::summary(n).json(crate::textfmt::SUMMARY_PT)));
        }
        if let Some(t) = &n.callout {
            put("callout", Some(json!(t)));
            put("calloutFormat", Some(crate::textfmt::callout(n).json(crate::textfmt::CALLOUT_PT)));
        }
        if let Some(img) = &n.image {
            put("image", Some(json!(image_name(img))));
            for (k, p) in [("imageLook", crate::imaging::P_IMG_FX), ("imageFrame", crate::imaging::P_IMG_FRAME), ("imageAlt", crate::imaging::P_IMG_ALT)] {
                put(k, n.prop(p).map(|v| json!(v)));
            }
            put("imageScale", Some(json!(crate::imaging::scale(n))));
            put("imagePosition", Some(json!(crate::imaging::position(n))));
        }
        put("formula", n.formula.as_ref().map(|f| json!(f)));
        if let Some(t) = &n.table {
            put("table", Some(json!(t)));
            put("tableFormat", n.prop(crate::table::P_TABLE_FMT).map(|v| json!(v)));
        }
        put("children", Some(if deep { Json::Array(n.children.iter().map(|&c| crate::model::deep(|| self.node_json(c, true))).collect()) } else { json!(n.children.len()) }));
        Json::Object(o)
    }
}
