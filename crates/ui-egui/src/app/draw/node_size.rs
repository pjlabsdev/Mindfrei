//! Größe eines Punkts: Text, Tabellen, Formeln, Bilder, Astfarben.

use super::*;

pub(super) const ICON: f32 = 17.0;

/// Breite der Symbole vor dem Text, mit etwas Luft dahinter.
pub(super) fn icons_width(n: usize) -> f32 {
    if n == 0 {
        0.0
    } else {
        n as f32 * ICON + 3.0
    }
}

pub(super) const ROW2: f32 = 19.0;

/// Schriftgröße eines Punkts (Ebene × eigener Faktor).
pub fn node_font(map: &Map, id: NodeId, depth: usize) -> f32 {
    font_size(depth) * map.nodes[id].font_scale.unwrap_or(1.0)
}

/// Größe eines Cliparts im Punkt.
pub const CLIP: f32 = 56.0;

/// Gesetzte Formel eines Punkts (Größe etwas über der Schrift des Punkts).
pub fn formula_box(map: &Map, id: NodeId, depth: usize, text_w: &dyn Fn(&str, f32, bool) -> f32) -> Option<crate::formula::Boxed> {
    let tex = map.nodes[id].formula.as_deref()?;
    let m = crate::formula::parse(tex).unwrap_or_else(|_| crate::formula::Math::Text(tex.to_string(), false));
    let fs = node_font(map, id, depth).max(13.0) * 1.1;
    Some(crate::formula::layout(&m, fs, &|s, size, _| text_w(s, size, false)))
}

/// Bildgröße im Punkt (höchstens 180 × 140, mal dem Faktor des Bilds; kleine Bilder nicht vergrößert).
pub fn image_box(map: &Map, id: NodeId, images: &dyn Images) -> Option<(f32, f32)> {
    let key = map.nodes[id].image.as_deref()?;
    let k = mindfrei_core::imaging::scale(&map.nodes[id]);
    if key.starts_with("clip:") {
        return Some((CLIP * k, CLIP * k));
    }
    let (w, h) = images.size(key).unwrap_or((120.0, 80.0));
    let s = (180.0 * k / w.max(1.0)).min(140.0 * k / h.max(1.0)).min(k);
    Some((w * s, h * s))
}

pub fn is_bold(map: &Map, id: NodeId, depth: usize) -> bool {
    map.is_bold(id, depth)
}

/// Text, wie er im Punkt steht (mit Nummer, wenn eingeschaltet).
pub fn display_text(map: &Map, id: NodeId) -> String {
    display_text_of(map, id, super::marked_text(map, id).as_deref().unwrap_or(&map.nodes[id].text))
}

/// Wie `display_text`, aber mit einem anderen Text (z. B. dem gerade getippten).
pub fn display_text_of(map: &Map, id: NodeId, t: &str) -> String {
    if map.style.numbering {
        if let Some(n) = map.number(id) {
            return format!("{n}  {t}");
        }
    }
    t.to_string()
}

/// Symbole eines Punkts, einschließlich Fortschritt aus der Aufgabe.
pub fn icons_of(map: &Map, id: NodeId) -> Vec<String> {
    let n = &map.nodes[id];
    let mut v = n.icons.clone();
    if let Some(p) = n.attr(TASK_PROGRESS).and_then(|p| p.trim_end_matches('%').trim().parse::<u32>().ok()) {
        if !v.iter().any(|i| i.ends_with('%')) {
            v.push(format!("{}%", (p.min(100) / 25) * 25));
        }
    }
    v
}

pub fn task_line(map: &Map, id: NodeId) -> Option<String> {
    let n = &map.nodes[id];
    let mut parts = Vec::new();
    if let Some(o) = n.attr(TASK_OWNER) {
        parts.push(o.to_string());
    }
    match (n.attr(TASK_START), n.attr(TASK_END)) {
        // Meilenstein: nur sein Tag, wie die Raute in der Gantt-Ansicht
        (a, b) if (a.is_some() || b.is_some()) && crate::more::is_milestone(n) => parts.push(format!("◆ {}", short_date(b.or(a).unwrap_or_default()))),
        (Some(a), Some(b)) => parts.push(format!("{} – {}", short_date(a), short_date(b))),
        (Some(a), None) => parts.push(crate::i18n::trf("ab {}", &[&short_date(a)])),
        (None, Some(b)) => parts.push(crate::i18n::trf("bis {}", &[&short_date(b)])),
        _ => {}
    }
    if let Some(p) = n.attr(TASK_PROGRESS) {
        parts.push(format!("{} %", p.trim_end_matches('%').trim()));
    }
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

/// Zeile unter dem Text: Aufgabe, hochgerechnete Zahlen und Verweise auf Quellen.
pub fn info_line(map: &Map, id: NodeId) -> Option<String> {
    let own = |key: &str| map.nodes[id].prop(key).map(str::to_string);
    let parts: Vec<String> = [task_line(map, id), own(mindfrei_core::rollup::P_LABEL), own(mindfrei_core::sources::P_CITE_LABEL)].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

/// Datum als „TT.MM.“; akzeptiert JJJJ-MM-TT und TT.MM.JJJJ.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    let (y, m, d): (i32, u32, u32) = if let Some((y, rest)) = s.split_once('-') {
        let (m, d) = rest.split_once('-')?;
        (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    } else {
        let mut it = s.split('.').filter(|x| !x.is_empty());
        let d = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let y = it.next()?.parse().ok()?;
        (y, m, d)
    };
    // nur plausible Daten – Tippfehler wie „20226“ sollen die Gantt-Ansicht nicht sprengen
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => return None,
    };
    ((1900..=2200).contains(&y) && (1..=days).contains(&d)).then_some((y, m, d))
}

pub fn day_number(y: i32, m: u32, d: u32) -> i64 {
    // Tage seit 1970-01-01 (proleptischer gregorianischer Kalender)
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn short_date(s: &str) -> String {
    parse_date(s).map(|(_, m, d)| format!("{d:02}.{m:02}.")).unwrap_or_else(|| s.to_string())
}

/// Was unter dem Text steht: ein Tag oder die Zeile zur Aufgabe, mit seiner Breite.
pub(super) enum Under {
    Tag(String, f32),
    Info(String, f32),
}

impl Under {
    pub(super) fn width(&self) -> f32 {
        match self {
            Under::Tag(_, w) | Under::Info(_, w) => *w,
        }
    }
}

/// Breite, ab der Tags in eine weitere Zeile rücken; ein Punkt mit eigener Breite behält sie.
const UNDER_W: f32 = 320.0;

/// Tags und Aufgabe unter dem Text, auf Zeilen verteilt.
pub(super) fn rows_under(map: &Map, id: NodeId, depth: usize, text_w: &dyn Fn(&str, f32, bool) -> f32) -> Vec<Vec<Under>> {
    let n = &map.nodes[id];
    let limit = if n.prop(crate::model::P_WIDTH).is_some() { wrap_width(map, id, depth) } else { UNDER_W };
    let tags = n.tags().into_iter().map(|mut t| {
        let mut w = text_w(&t, 11.0, false) + 14.0;
        // ein Tag, der allein schon zu lang ist, endet mit „…“
        if w > limit && t.chars().count() > 12 {
            let keep = ((t.chars().count() as f32 * limit / w) as usize).max(12);
            t = t.chars().take(keep - 1).collect::<String>().trim_end().to_string() + "…";
            w = text_w(&t, 11.0, false) + 14.0;
        }
        Under::Tag(t, w)
    });
    let info = info_line(map, id).map(|t| {
        let w = text_w(&t, 11.5, false) + 4.0;
        Under::Info(t, w)
    });
    let (mut rows, mut used) = (Vec::<Vec<Under>>::new(), 0.0);
    for it in tags.chain(info) {
        match rows.last_mut().filter(|_| used + it.width() <= limit) {
            Some(row) => {
                used += it.width();
                row.push(it);
            }
            None => {
                used = it.width();
                rows.push(vec![it]);
            }
        }
    }
    rows
}

pub(super) fn row_width(row: &[Under]) -> f32 {
    row.iter().map(Under::width).sum()
}

/// Größe eines Punkts. `lines` sind die umbrochenen Zeilen des angezeigten Texts.
pub fn measure(map: &Map, id: NodeId, depth: usize, lines: &[String], text_w: &dyn Fn(&str, f32, bool) -> f32, images: &dyn Images) -> (f32, f32) {
    with_node_font(map, id, || measure_inner(map, id, depth, lines, text_w, images))
}

pub(super) fn measure_inner(map: &Map, id: NodeId, depth: usize, lines: &[String], text_w: &dyn Fn(&str, f32, bool) -> f32, images: &dyn Images) -> (f32, f32) {
    let n = &map.nodes[id];
    let pad = node_pad(map, id, depth);
    let (w, h) = content_size(map, id, depth, lines, text_w, images);
    let w = w + 2.0 * pad.x;
    let h = h + 2.0 * pad.y;
    // eigene Breite/Mindesthöhe; Formen wie Raute und Ellipse brauchen Platz um den Text
    let w = n.prop_f32(crate::model::P_WIDTH).map_or(w, |fw| w.max(fw));
    let h = n.prop_f32(crate::model::P_HEIGHT).map_or(h, |fh| h.max(fh));
    shape_outer(frame_shape(map, id, depth), w, h)
}

/// Größe des Inhalts eines Punkts ohne Innenabstand und Form: Text, Zeichen, Bild, Formel, Tabelle.
pub(super) fn content_size(map: &Map, id: NodeId, depth: usize, lines: &[String], text_w: &dyn Fn(&str, f32, bool) -> f32, images: &dyn Images) -> (f32, f32) {
    let n = &map.nodes[id];
    let fs = node_font(map, id, depth);
    let bold = is_bold(map, id, depth);
    let tw = {
        let _spaced = Spaced::new(node_lettering(map, id, depth));
        lines.iter().map(|l| text_w(l, fs, bold)).fold(0.0f32, f32::max)
    };
    let icons = icons_width(icons_of(map, id).len());
    let markers = markers_w(n);
    let under = rows_under(map, id, depth, text_w);
    let img = image_box(map, id, images);
    let fb = formula_box(map, id, depth, text_w);
    let tb = TableGrid::of(map, id, text_w).map(|g| g.size());
    // Bild links oder rechts neben dem Text statt darüber/darunter
    let side_img = img.filter(|_| matches!(mindfrei_core::imaging::position(n), "left" | "right"));
    let img = if side_img.is_some() { None } else { img };
    let w = (icons + tw + markers)
        .max(under.iter().map(|r| row_width(r)).fold(0.0, f32::max))
        .max(img.map(|i| i.0).unwrap_or(0.0))
        .max(fb.as_ref().map(|b| b.w).unwrap_or(0.0))
        .max(tb.map(|t| t.0).unwrap_or(0.0))
        .max(if depth == 0 { 80.0 } else { 24.0 });
    let text_h = if n.text.trim().is_empty() && (fb.is_some() || tb.is_some() || img.is_some() || side_img.is_some()) { 0.0 } else { lines.len().max(1) as f32 * fs * 1.3 * mindfrei_core::look::line_spacing(n) };
    let h = text_h
        + under.len() as f32 * ROW2
        + img.map(|i| i.1 + 6.0).unwrap_or(0.0)
        + fb.as_ref().map(|b| b.asc + b.desc + 6.0).unwrap_or(0.0)
        + tb.map(|t| t.1 + 6.0).unwrap_or(0.0);
    match side_img {
        Some((iw, ih)) => (w + iw + 8.0, h.max(ih)),
        None => (w, h),
    }
}

/// Umrissform für Größe und Textfläche: eigene Form, sonst die Form der Designvorlage.
pub fn frame_shape(map: &Map, id: NodeId, depth: usize) -> Option<&str> {
    let n = &map.nodes[id];
    node_shape(map, n, depth).or_else(|| design_of(map).and_then(|(d, _)| design_kind(d.level(depth, n.free.is_some()).shape)))
}

/// Form eines Punkts der Ebene `depth`: seine eigene, sonst die für die Map gewählte. In der
/// Blasen-Anordnung sind Punkte ohne gewählte Form Ellipsen. None = wie Design und Ebene es vorgeben.
pub fn node_shape<'a>(map: &Map, n: &'a crate::model::Node, depth: usize) -> Option<&'a str> {
    let bubble = map.style.layout == LayoutKind::Bubble;
    let chosen = match (depth, map.style.main_shape) {
        (0, _) | (_, None) => None,
        (1, main) => main,
        (_, main) if n.free.is_some() => main,
        _ => bubble.then_some(map.style.shape),
    };
    n.prop(crate::model::P_SHAPE).or(chosen.map(Shape::id)).or(bubble.then_some("ellipse"))
}

pub(super) fn markers_w(n: &crate::model::Node) -> f32 {
    let w = (if n.note.is_empty() { 0.0 } else { 14.0 })
        + if n.link.is_some() { LINK_W } else { 0.0 }
        + if n.has_comments() { 15.0 } else { 0.0 }
        + if n.prop(crate::model::P_ATTACH).is_some() { 13.0 } else { 0.0 }
        + if n.locked() { 13.0 } else { 0.0 }
        + if n.prop(crate::model::P_REMIND).is_some() { 13.0 } else { 0.0 };
    // etwas Luft zwischen Text und erstem Zeichen
    if w > 0.0 {
        w + 3.0
    } else {
        0.0
    }
}

// ---------- Farben ----------

/// Gespeicherte Astfarbe eines Punkts: eigene Farbe (ab Ebene 1) oder die seines Hauptasts.
pub(super) fn branch_raw(map: &Map, id: NodeId) -> Option<&str> {
    if map.depth(id) >= 1 {
        if let Some(c) = map.nodes[id].color.as_deref() {
            return Some(c);
        }
    }
    map.nodes[map.branch_of(id)?].color.as_deref()
}

/// Hat der Ast „Keine Farbe“? Dann neutrale Linien und Hauptthemen ohne Füllung.
pub fn branch_uncolored(map: &Map, id: NodeId) -> bool {
    crate::theme::is_no_color(branch_raw(map, id))
}

pub fn branch_color(map: &Map, t: &Theme, id: NodeId) -> Color32 {
    match branch_raw(map, id) {
        Some(c) if crate::theme::is_no_color(Some(c)) => return mix(t.muted, t.text, 0.3),
        Some(c) => {
            if let Some(c) = parse_hex(c) {
                return c;
            }
        }
        None => {}
    }
    if map.branch_of(id).is_none() {
        return t.root_fill;
    }
    let idx = branch_index(map, id);
    if let Some((d, pal)) = design_of(map).filter(|_| rainbow_switched(map)) {
        // das Farbthema des Designs kennt nur dessen eigene Farbfolge
        let c = if map.style.rainbow { Some(d.rainbow_hue(pal, idx)) } else { d.branch_color(pal, None) };
        if let Some(c) = c {
            return c.to_opaque();
        }
    }
    if !map.style.rainbow {
        return t.branches[0];
    }
    t.branches[idx % t.branches.len()]
}

/// Designvorlage der Map samt Farbschema, wenn die Map eine hat.
pub fn design_of(map: &Map) -> Option<(&'static mindfrei_core::edraw::D, &'static mindfrei_core::edraw::Pal)> {
    mindfrei_core::edraw::mode::of_style(&map.style)
}

/// Nummer des Hauptasts, zu dem ein Punkt gehört.
pub(super) fn branch_index(map: &Map, id: NodeId) -> usize {
    map.branch_of(id).and_then(|b| map.nodes[map.root].children.iter().position(|&c| c == b)).unwrap_or(0)
}

/// Hat jemand den Regenbogen anders gestellt, als die Designvorlage ihn mitbringt?
pub(super) fn rainbow_switched(map: &Map) -> bool {
    design_of(map).is_some_and(|(d, _)| d.rainbow != map.style.rainbow)
}

/// Farbe eines Designs für einen Punkt: Akzentfarben wechseln je Hauptast (Regenbogen),
/// eine eigene Astfarbe ersetzt sie.
pub fn design_paint(map: &Map, id: NodeId, paint: mindfrei_core::edraw::P) -> Option<Color32> {
    let (d, pal) = design_of(map)?;
    if paint.is_accent() && map.depth(id) >= 1 {
        if let Some(c) = branch_raw(map, id) {
            if crate::theme::is_no_color(Some(c)) {
                return None;
            }
            if let Some(c) = parse_hex(c) {
                return Some(c);
            }
        }
    }
    let b = branch_index(map, id);
    // die Mitte behält ihre Farben, nur die Äste wechseln im Regenbogen
    let rainbow = if map.depth(id) >= 1 { map.style.rainbow.then_some(b) } else { d.rainbow.then_some(mindfrei_core::edraw::ROOT) };
    paint.resolve(pal, rainbow, d.colors())
}

pub fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

// ---------- Kanten ----------

pub use crate::route::edge_points;

/// Punkt auf halber Länge eines mehrteiligen Wegs.
pub fn path_middle(path: &[[Pos2; 4]]) -> Pos2 {
    let pts: Vec<Pos2> = path.iter().flat_map(|c| bezier_points(*c, 16)).collect();
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if acc + d >= total / 2.0 && d > 0.0 {
            return w[0] + (w[1] - w[0]) * ((total / 2.0 - acc) / d);
        }
        acc += d;
    }
    pts.first().copied().unwrap_or(Pos2::ZERO)
}

/// Griff an einer ausgewählten Beziehung: Beschriftung, Anfang, Ende oder Mittelstück.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowPart {
    Label,
    From,
    To,
    Mid,
    /// Wegpunkt mit seiner Nummer
    Via(u8),
}

/// Biegepunkt in der Mitte einer Linie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiddleGrip {
    /// Stelle auf der Kurve (0 = Anfang, 1 = Ende)
    pub t: f32,
    /// Punkt auf der Linie, der mit dem Griff wandert
    pub on_line: Pos2,
    /// Lage des Griffs; nur wenn die Beschriftung die ganze Linie verdeckt, neben der Linie
    pub at: Pos2,
}

/// Was ein Ziehpunkt biegt: den Ast zu einem Punkt oder eine Beziehung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BendTarget {
    Node(NodeId),
    Arrow(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Viele Tags machen einen Punkt höher, nicht beliebig breit; eine eigene Breite gilt auch für sie.
    #[test]
    fn many_tags_take_more_rows() {
        let mut map = Map::new("Mitte");
        let id = map.root;
        let w = |s: &str, size: f32, _: bool| s.chars().count() as f32 * size * 0.5;
        map.nodes[id].attributes.push((crate::model::TAGS.into(), "eins, zwei".into()));
        assert_eq!(rows_under(&map, id, 0, &w).len(), 1);
        let tags = (0..20).map(|i| format!("marke{i}")).collect::<Vec<_>>().join(", ");
        map.nodes[id].attributes[0].1 = tags;
        let rows = rows_under(&map, id, 0, &w);
        assert!(rows.len() > 1 && rows.iter().all(|r| row_width(r) <= UNDER_W));
        assert_eq!(rows.iter().map(Vec::len).sum::<usize>(), 20);
        map.nodes[id].set_prop(crate::model::P_WIDTH, Some("200"));
        assert!(rows_under(&map, id, 0, &w).iter().all(|r| row_width(r) <= 200.0));
    }
}
