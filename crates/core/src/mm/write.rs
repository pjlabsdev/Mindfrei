//! Schreiben im mm-Format.

use super::*;

pub fn write(map: &Map) -> String {
    // Kennungen für alle Punkte, auf die Beziehungen zeigen
    let mut map = map.clone();
    for a in map.arrows.clone() {
        map.ensure_uid(a.to);
        map.ensure_uid(a.from);
    }
    let map = &map;
    let mut s = String::from("<map version=\"freeplane 1.9.13\">\n");
    s.push_str("<!--Erstellt mit Mindfrei. Zum Ansehen in Freeplane oder Mindfrei öffnen.-->\n");
    write_tree(map, &mut s);
    // weitere Seiten: eigene Bäume in einem Element, das Freeplane überspringt
    for p in &map.pages {
        let mut pm = p.map.clone();
        pm.pages.clear();
        for a in pm.arrows.clone() {
            pm.ensure_uid(a.to);
            pm.ensure_uid(a.from);
        }
        s.push_str(&format!("<mindfrei_page TITLE=\"{}\">\n", escape(&p.title)));
        write_tree(&pm, &mut s);
        s.push_str("</mindfrei_page>\n");
    }
    s.push_str("</map>\n");
    s
}

fn write_tree(map: &Map, s: &mut String) {
    for raw in map.nodes[map.root].raw_xml.iter().filter(|r| beside_root(r)) {
        s.push_str(raw.trim());
        s.push('\n');
    }
    write_node(map, map.root, 0, s);
}

/// Freeplane erwartet diese Angaben vor dem zentralen Thema, nicht darin.
fn beside_root(raw: &str) -> bool {
    raw.starts_with("<attribute_registry") || raw.starts_with("<bookmarks")
}

/// Angabe eines anderen Programms, siehe `keep` beim Lesen.
fn kept<'a>(n: &'a Node, key: &str, usual: &'a str) -> &'a str {
    n.extra_attrs.iter().find(|(k, _)| k == key).map_or(usual, |(_, v)| v)
}

pub(super) fn write_node(map: &Map, id: NodeId, depth: usize, s: &mut String) {
    let n = &map.nodes[id];
    let ind = "  ".repeat(depth);
    s.push_str(&ind);
    s.push_str("<node TEXT=\"");
    s.push_str(&escape(&n.text));
    s.push('"');
    if !n.uid.is_empty() {
        s.push_str(&format!(" ID=\"{}\"", escape(&n.uid)));
    }
    if depth == 1 {
        s.push_str(if n.side == Side::Left { " POSITION=\"left\"" } else { " POSITION=\"right\"" });
    }
    if let Some((x, y)) = n.free {
        // die Datei kennt für freie Themen nur eine Lage: eine zusätzliche Verschiebung gehört dazu
        let (dx, dy) = n.offset.unwrap_or_default();
        let (x, y) = (x + dx, y + dy);
        s.push_str(&format!(" FREE=\"true\" HGAP_QUANTITY=\"{:.1} pt\" VSHIFT_QUANTITY=\"{:.1} pt\"", no_minus(x), no_minus(y)));
    }
    if let (None, Some((x, y))) = (n.free, n.offset) {
        s.push_str(&format!(" HGAP_QUANTITY=\"{:.1} pt\" VSHIFT_QUANTITY=\"{:.1} pt\"", no_minus(x), no_minus(y)));
    }
    if let Some(b) = n.bend {
        s.push_str(&format!(" MINDFREI_BEND=\"{}\"", encode_bend(b)));
    }
    if let Some(sm) = &n.summary {
        s.push_str(&format!(" MINDFREI_SUMMARY=\"{}\"", escape(sm)));
    }
    if let Some(c) = &n.callout {
        s.push_str(&format!(" MINDFREI_CALLOUT=\"{}\"", escape(c)));
    }
    if let Some(a) = &n.align {
        s.push_str(&format!(" MINDFREI_ALIGN=\"{}\"", escape(a)));
    }
    if let Some(f) = &n.formula {
        s.push_str(&format!(" MINDFREI_FORMULA=\"{}\"", escape(f)));
    }
    if let Some(t) = &n.table {
        s.push_str(&format!(" MINDFREI_TABLE=\"{}\"", escape(&crate::model::encode_table(t))));
    }
    if !n.changes.is_empty() {
        s.push_str(&format!(" {}=\"{}\"", crate::track::FILE_KEY, escape(&crate::track::encode(&n.changes))));
    }
    if depth == 0 && (!map.page_title.is_empty() || !map.pages.is_empty()) {
        s.push_str(&format!(" MINDFREI_PAGE=\"{}\"", escape(&map.page_title)));
        if map.page_index > 0 {
            s.push_str(&format!(" MINDFREI_PAGE_INDEX=\"{}\"", map.page_index));
        }
    }
    if let Some(c) = &n.text_color {
        s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
    }
    if depth == 0 && map.style != crate::model::MapStyle::default() {
        s.push_str(&format!(" MINDFREI_STYLE=\"{}\"", escape(&map.style.encode())));
    }
    if n.folded && !n.children.is_empty() {
        s.push_str(" FOLDED=\"true\"");
    }
    if crate::theme::is_no_color(n.background.as_deref()) {
        s.push_str(" MINDFREI_BACKGROUND=\"none\"");
    } else if let Some(b) = &n.background {
        s.push_str(&format!(" BACKGROUND_COLOR=\"{}\"", escape(b)));
    }
    if crate::theme::is_no_color(n.color.as_deref()) {
        s.push_str(" MINDFREI_BRANCH=\"none\"");
    }
    if let Some(l) = &n.link {
        s.push_str(&format!(" LINK=\"{}\"", escape(l)));
    }
    for (k, v) in &n.extra_attrs {
        if k == "COLOR" || k == "POSITION" || k.contains(':') {
            continue;
        }
        s.push_str(&format!(" {}=\"{}\"", k, escape(v)));
    }
    s.push_str(">\n");
    let edge_extra: Vec<_> = n.extra_attrs.iter().filter_map(|(k, v)| k.strip_prefix("edge:").map(|k| (k, v))).collect();
    let edge_color = n.color.as_deref().filter(|c| !crate::theme::is_no_color(Some(c)));
    if edge_color.is_some() || !edge_extra.is_empty() {
        s.push_str(&format!("{ind}  <edge"));
        if let Some(c) = edge_color {
            s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
        }
        for (k, v) in edge_extra {
            s.push_str(&format!(" {k}=\"{}\"", escape(v)));
        }
        s.push_str("/>\n");
    }
    if n.bold || n.not_bold || n.italic || n.font_scale.is_some() || n.font.is_some() || n.underline || n.strike {
        s.push_str(&format!("{ind}  <font"));
        if let Some(f) = &n.font {
            s.push_str(&format!(" NAME=\"{}\"", escape(f)));
        }
        if n.bold {
            s.push_str(" BOLD=\"true\"");
        } else if n.not_bold {
            s.push_str(" BOLD=\"false\"");
        }
        if n.italic {
            s.push_str(" ITALIC=\"true\"");
        }
        if n.underline {
            s.push_str(" UNDERLINE=\"true\"");
        }
        if n.strike {
            s.push_str(" STRIKETHROUGH=\"true\"");
        }
        // erst auf die gespeicherten Stellen runden, damit beide Angaben zusammenpassen
        if let Some(f) = n.font_scale.map(|f| (f * 1.0e4).round() / 1.0e4) {
            s.push_str(&format!(" SIZE=\"{:.0}\"", 12.0 * f));
            // genaue Größe für Mindfrei (Freeplane kennt nur ganze Punkte)
            s.push_str(&format!(" MINDFREI_SCALE=\"{f:.4}\""));
        }
        s.push_str("/>\n");
    }
    if let Some(img) = &n.image {
        s.push_str(&format!("{ind}  <hook NAME=\"ExternalObject\" URI=\"{}\" SIZE=\"{}\"/>\n", escape(&picture_to_uri(img)), escape(kept(n, "hook:SIZE", "1.0"))));
    }
    for i in &n.icons {
        s.push_str(&format!("{ind}  <icon BUILTIN=\"{}\"/>\n", escape(i)));
    }
    if let Some(c) = &n.boundary {
        s.push_str(&format!("{ind}  <cloud COLOR=\"{}\" SHAPE=\"{}\"/>\n", escape(c), escape(kept(n, "cloud:SHAPE", "ROUND_RECT"))));
    }
    for (k, v) in &n.attributes {
        s.push_str(&format!("{ind}  <attribute NAME=\"{}\" VALUE=\"{}\"/>\n", escape(k), escape(v)));
    }
    for a in map.arrows.iter().filter(|a| a.from == id) {
        let lk = crate::look::ArrowLook::of(a);
        s.push_str(&format!(
            "{ind}  <arrowlink DESTINATION=\"{}\" STARTARROW=\"{}\" ENDARROW=\"{}\"",
            escape(&map.nodes[a.to].uid),
            if lk.start { "DEFAULT" } else { "NONE" },
            if lk.end { "DEFAULT" } else { "NONE" }
        ));
        if let Some(l) = &a.look {
            s.push_str(&format!(" MINDFREI_LOOK=\"{}\"", escape(l)));
            if lk.shape == crate::look::LineShape::Straight {
                s.push_str(" SHAPE=\"LINE\"");
            }
            if let Some(d) = lk.dash.freeplane() {
                s.push_str(&format!(" DASH=\"{d}\""));
            }
            s.push_str(&format!(" WIDTH=\"{}\"", lk.width.round().max(1.0)));
        }
        if !a.label.is_empty() {
            s.push_str(&format!(" MIDDLE_LABEL=\"{}\"", escape(&a.label)));
        }
        if let Some(c) = &a.color {
            s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
        }
        if let Some(b) = a.bend {
            s.push_str(&format!(" MINDFREI_BEND=\"{}\"", encode_bend(b)));
        }
        s.push_str("/>\n");
    }
    if !n.note.trim().is_empty() {
        s.push_str(&format!("{ind}  <richcontent TYPE=\"NOTE\"><html><head></head><body>"));
        for line in n.note.lines() {
            s.push_str("<p>");
            s.push_str(&escape(line));
            s.push_str("</p>");
        }
        s.push_str("</body></html></richcontent>\n");
    }
    for raw in n.raw_xml.iter().filter(|r| depth > 0 || !beside_root(r)) {
        s.push_str(&ind);
        s.push_str("  ");
        s.push_str(raw.trim());
        s.push('\n');
    }
    for &c in &n.children {
        crate::model::deep(|| write_node(map, c, depth + 1, s));
    }
    s.push_str(&ind);
    s.push_str("</node>\n");
}

/// Knapp unter null hieße gerundet „-0.0“ und nach dem nächsten Öffnen „0.0“: dieselbe Map, andere Datei.
fn no_minus(v: f32) -> f32 {
    if v.abs() < 0.05 { 0.0 } else { v }
}
