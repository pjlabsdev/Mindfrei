//! Anordnungs-, Design- und Farbgalerien.

use crate::app::syslook::SysUi as _;
use super::*;

/// Vorschau einer Designvorlage: Farben, Form und Linie.
/// Große Schaltfläche mit Vorschau der aktuellen Anordnung; öffnet alle Anordnungen.
pub(super) fn layout_button(ui: &mut Ui, k: &Tok, cur: LayoutKind) -> egui::Response {
    if let Some(r) = quick::solo(ui, k, "Alle 31 Anordnungen zeigen", false, true) {
        return r;
    }
    let label = crate::i18n::tr("Weitere");
    let (rect, resp) = ui.allocate_exact_size(vec2(74.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), label, rect);
    quick::named(ui, "menu.layouts", rect);
    paint_fill(ui, rect, 5.0, &resp, k, false, true);
    let p = ui.painter();
    layout_thumb(p, Rect::from_center_size(pos2(rect.center().x - 6.0, rect.top() + 20.0), vec2(46.0, 30.0)), cur, k.accent, k.text);
    p.text(pos2(rect.center().x, rect.top() + 39.0), Align2::CENTER_TOP, label, FontId::proportional(12.5), k.text);
    syslook::chevron(p, pos2(rect.center().x + 26.0, rect.top() + 20.0), k.text);
    resp.tip(crate::i18n::tr("Alle 31 Anordnungen zeigen"))
}

pub(super) fn layout_card(ui: &mut Ui, k: &Tok, kind: LayoutKind, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 78.0), Sense::click());
    paint_fill(ui, rect, 6.0, &resp, k, on, true);
    let p = ui.painter();
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
    layout_thumb(p, Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(80.0, 50.0)), kind, k.accent, k.text);
    crate::app::syslook::tile_label(p, pos2(rect.center().x, rect.bottom() - 11.0), rect.width() - 6.0, crate::i18n::tr(kind.label()), 11.0, k.text);
    resp.tip(crate::i18n::tr(kind.label()))
}

/// Name einer Ausrichtung; bei der Fischgräte zählt, wo der Kopf liegt.
pub(super) fn direction_label(dir: crate::model::Direction, kind: LayoutKind) -> &'static str {
    match kind {
        LayoutKind::Fishbone => "Kopf rechts",
        LayoutKind::FishboneLeft => "Kopf links",
        LayoutKind::FishboneTop => "Kopf oben",
        LayoutKind::FishboneBottom => "Kopf unten",
        _ => dir.label(),
    }
}

pub(super) fn direction_card(ui: &mut Ui, k: &Tok, dir: crate::model::Direction, kind: LayoutKind, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 78.0), Sense::click());
    paint_fill(ui, rect, 6.0, &resp, k, on, true);
    let p = ui.painter();
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
    layout_thumb(p, Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(80.0, 50.0)), kind, k.accent, k.text);
    crate::app::syslook::tile_label(p, pos2(rect.center().x, rect.bottom() - 11.0), rect.width() - 6.0, crate::i18n::tr(direction_label(dir, kind)), 11.0, k.text);
    resp.tip(crate::i18n::tr(direction_label(dir, kind)))
}

/// Vorschau einer Anordnung: dieselbe Berechnung wie die Map, an einer kleinen Beispiel-Map.
pub fn layout_thumb(p: &egui::Painter, r: Rect, kind: LayoutKind, accent: Color32, line: Color32) {
    use crate::layout::{self, Dir};
    let mut m = crate::model::Map::new("");
    for i in 0..4 {
        let b = m.add_child(m.root, "");
        if i % 2 == 1 {
            m.nodes[b].side = crate::model::Side::Left;
        }
        for _ in 0..2 {
            m.add_child(b, "");
        }
    }
    let l = layout::compute(&m, kind, &|_, d| if d == 0 { (54.0, 22.0) } else if d == 1 { (40.0, 14.0) } else { (30.0, 10.0) });
    let b = l.bounds;
    let s = (r.width() / b.w.max(1.0)).min(r.height() / b.h.max(1.0));
    let off = r.center() - vec2((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    let tp = |x: f32, y: f32| pos2(off.x + x * s, off.y + y * s);
    let stroke = Stroke::new(1.0, line.gamma_multiply(0.7));
    for a in &l.axes {
        let pts: Vec<Pos2> = a.iter().map(|&(x, y)| tp(x, y)).collect();
        p.add(egui::Shape::line(pts, Stroke::new(if kind.plain_axes() { 0.8 } else { 1.6 }, if kind.plain_axes() { line.gamma_multiply(0.5) } else { accent })));
    }
    for q in &l.placed {
        let Some(par) = m.nodes[q.id].parent else { continue };
        let Some(pp) = l.get(par) else { continue };
        if let Some(pts) = l.link(q.id) {
            p.add(egui::Shape::line(pts.iter().map(|&(x, y)| tp(x, y)).collect(), stroke));
        } else if q.dir == Dir::Spine {
            if kind == LayoutKind::TimelineLeft {
                p.line_segment([tp(q.rect.right(), q.rect.center().1), tp(pp.rect.x, pp.rect.center().1)], Stroke::new(1.6, accent));
            } else if l.axes.is_empty() {
                p.line_segment([tp(pp.rect.right(), pp.rect.center().1), tp(q.rect.x, q.rect.center().1)], Stroke::new(1.6, accent));
            }
        } else if let Some((a, c)) = draw::edge_points(pp, q, crate::model::Shape::Rect) {
            let (a, c) = (tp(a.0, a.1), tp(c.0, c.1));
            if matches!(q.dir, Dir::List | Dir::ListUp) {
                p.add(egui::Shape::line(vec![a, pos2(a.x, c.y), c], stroke));
            } else {
                p.line_segment([a, c], stroke);
            }
        }
    }
    for q in &l.placed {
        let rr = Rect::from_min_max(tp(q.rect.x, q.rect.y), tp(q.rect.right(), q.rect.bottom()));
        let fill = if q.depth == 0 { accent } else if q.depth == 1 { accent.gamma_multiply(0.55) } else { line.gamma_multiply(0.35) };
        p.rect_filled(rr, 1.5, fill);
    }
}

/// Größe einer Karte in den Galerien „Alle Designs“ und „Farben“.
pub(super) const GALLERY_CARD: Vec2 = vec2(124.0, 100.0);

/// Karten einer Galerie in Gruppen, fünf je Zeile, mit Überschriften – gemeinsamer Aufbau von
/// „Alle Designs“ und „Farben“.
pub(super) fn gallery_grid<T>(ui: &mut Ui, k: &Tok, id: &str, groups: &[(&str, Vec<T>)], mut card: impl FnMut(&mut Ui, &T) -> bool) -> Option<usize> {
    let mut picked = None;
    let mut n = 0;
    egui::ScrollArea::vertical().id_salt(id).max_height(560.0).show(ui, |ui| {
        for (g, items) in groups {
            if items.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            ui.label(RichText::new(crate::i18n::tr(g)).small().color(k.dim));
            egui::Grid::new((id, *g)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for (i, it) in items.iter().enumerate() {
                    if card(ui, it) {
                        picked = Some(n);
                    }
                    n += 1;
                    if i % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
        }
    });
    picked
}

/// „Alle Designs“: gespeicherte Designs, dann die Vorlagen (Kreativ, Business, Projektmanagement, Hell, Dunkel).
pub(super) fn design_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let designs = crate::theme::designs();
    let cur = app.current_design();
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Designvorlagen"));
    // eigene Designs: gespeicherte Gestaltung der ganzen Map
    ui.label(RichText::new(crate::i18n::tr("Eigene Designs")).small().color(k.dim));
    let mut apply = None;
    let mut remove = None;
    for (i, (name, st)) in app.designs.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.button(name).tip(crate::i18n::tr("Dieses Design auf die Map anwenden")).clicked() {
                apply = Some(st.clone());
            }
            if ui.small_button("✕").tip_icon(crate::i18n::tr("Entfernen")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(st) = apply {
        app.exec("style.apply", serde_json::json!({"style": st}));
    }
    if let Some(i) = remove {
        app.designs.remove(i);
    }
    crate::app::syslook::field_row(ui, |ui| {
        crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut app.design_name).hint_text(crate::i18n::tr("Name")).desired_width(150.0)));
        let name = app.design_name.trim().to_string();
        if ui.add_enabled(!name.is_empty(), egui::Button::new(crate::i18n::tr("Aktuelles Design speichern"))).clicked() {
            let st = app.s.map.style.encode();
            app.designs.retain(|d| d.0 != name);
            app.designs.push((name, st));
            app.design_name.clear();
        }
    });
    ui.separator();
    let groups: Vec<(&str, Vec<&crate::theme::Design>)> = ["Kreativ", "Business", "Projektmanagement", "Hell", "Dunkel"].iter().map(|g| (*g, designs.iter().filter(|d| d.group == *g).collect())).collect();
    let all: Vec<&crate::theme::Design> = groups.iter().flat_map(|(_, v)| v.iter().copied()).collect();
    let picked = gallery_grid(ui, k, "designs", &groups, |ui, d| design_card(app, ui, k, d, cur.as_deref() == Some(d.name), GALLERY_CARD).clicked());
    if let Some(i) = picked {
        app.exec("style.design", serde_json::json!({"name": all[i].name}));
        ui.close();
    }
}

/// „Farben“: genauso aufgebaut wie „Alle Designs“ – Karten mit Vorschau der Map in jedem
/// Farbschema (Formen und Linien bleiben), dazu die Farbthemen von Mindfrei.
pub(super) fn color_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use mindfrei_core::edraw;
    let st = app.s.map.style.clone();
    let design = st.design.and_then(edraw::design);
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Farben"));
    ui.label(RichText::new(crate::i18n::tr("Nur die Farben wechseln – Formen und Linien bleiben")).small().color(k.dim));
    let auto_label = if design.is_some() { "Farbschema des Designs" } else { "Automatisch (hell/dunkel wie die Arbeitsfläche)" };
    if ui.sys_radio(st.palette.is_none() && (design.is_some() || st.theme.is_none()), crate::i18n::tr(auto_label)).clicked() {
        if design.is_some() {
            app.exec("style.palette", serde_json::json!({"name": null}));
        } else {
            app.exec("style.set", serde_json::json!({"theme": null}));
        }
    }
    ui.separator();
    // Farbschemata wie in EdrawMind
    enum Item {
        Pal(&'static edraw::Pal),
        Theme(&'static str),
    }
    let cur_pal = st.palette.or_else(|| design.map(|d| d.palette));
    let pals: Vec<Item> = edraw::palettes().iter().map(Item::Pal).collect();
    let themes: Vec<Item> = if design.is_none() {
        app.themes.iter().filter(|t| !edraw::designs().iter().any(|d| d.name == t.name)).map(|t| Item::Theme(t.name)).collect()
    } else {
        Vec::new()
    };
    let groups = [("Farbschemata", pals), ("Farbthemen", themes)];
    let mut picked: Option<serde_json::Value> = None;
    let mut picked_theme: Option<&'static str> = None;
    gallery_grid(ui, k, "colors", &groups, |ui, it| match it {
        Item::Pal(p) => {
            let mut s2 = st.clone();
            s2.palette = Some(p.id);
            let on = cur_pal == Some(p.id) && (design.is_some() || st.palette.is_some());
            let r = gallery_card(app, ui, k, p.name, &s2, on, GALLERY_CARD).tip(crate::i18n::trf("Farbschema „{}“", &[&crate::i18n::tr(p.name)]));
            if r.clicked() {
                picked = Some(serde_json::json!({"name": p.name}));
            }
            r.clicked()
        }
        Item::Theme(n) => {
            let mut s2 = st.clone();
            s2.theme = Some(n.to_string());
            s2.palette = None;
            let on = st.palette.is_none() && st.theme.as_deref() == Some(n);
            let r = gallery_card(app, ui, k, n, &s2, on, GALLERY_CARD).tip(crate::i18n::trf("Farbthema „{}“", &[&crate::i18n::tr(n)]));
            if r.clicked() {
                picked_theme = Some(n);
            }
            r.clicked()
        }
    });
    if let Some(v) = picked {
        app.exec("style.palette", v);
    }
    if let Some(n) = picked_theme {
        app.exec("style.set", serde_json::json!({"theme": n}));
    }
}

/// Vorschau einer Gestaltung: eine kleine Beispiel-Map, gezeichnet vom selben Zeichenkern wie
/// die Arbeitsfläche – so sehen Design- und Farbkarten genau aus wie das Ergebnis.
pub(crate) fn style_thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, st: &crate::model::MapStyle) {
    use crate::model::{Map, Side};
    let tr = crate::i18n::tr;
    let mut m = Map::new(tr("Idee"));
    m.style = st.clone();
    m.style.layout = LayoutKind::Mindmap;
    m.style.watermark = None;
    m.style.page = None;
    for i in 0..4 {
        let b = m.add_child(m.root, tr("Thema"));
        m.nodes[b].side = if i < 2 { Side::Right } else { Side::Left };
        for _ in 0..(if i % 2 == 0 { 2 } else { 1 }) {
            m.add_child(b, tr("Punkt"));
        }
    }
    map_thumb(app, p, rect, &m);
}

/// Kleine Vorschau einer ganzen Map (Vorlagen, Designs), gezeichnet wie auf der Arbeitsfläche.
pub(crate) fn map_thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, m: &crate::model::Map) {
    use crate::model::NodeId;
    let theme = app.style_theme(&m.style);
    let tw = |s: &str, size: f32, bold: bool| app.widths.width(p, s, size, bold);
    let lines: std::collections::HashMap<NodeId, Vec<String>> = (0..m.nodes.len()).map(|i| (i, vec![m.nodes[i].text.clone()])).collect();
    let measure = |id: NodeId, d: usize| draw::measure(m, id, d, &lines[&id], &tw, &app.images);
    let callout_w = |s: &str| tw(s, 12.5, false);
    let layout = crate::layout::compute_measured(m, m.root, m.style.layout, &measure, &callout_w);
    let b = layout.bounds;
    let pad = 6.0;
    let z = ((rect.width() - 2.0 * pad) / b.w.max(1.0)).min((rect.height() - 2.0 * pad) / b.h.max(1.0));
    let origin = rect.center() - vec2((b.x + b.w / 2.0) * z, (b.y + b.h / 2.0) * z);
    let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
    let none = std::collections::HashSet::new();
    let p = p.with_clip_rect(rect);
    p.rect_filled(rect, 4.0, theme.background);
    let scene = draw::Scene {
        map: m,
        layout: &layout,
        theme: &theme,
        lines: &lines_fn,
        text_w: &tw,
        z,
        origin,
        selected: None,
        multi: &none,
        images: &app.images,
        clip: None,
        hits: &none,
        sel_arrow: None,
        hover: None,
        ui: false,
    };
    let mut pen = draw::EguiPen { painter: &p };
    scene.draw(&mut pen);
}

/// Karte einer Galerie (Design oder Farben): Vorschau oben, Name darunter.
pub(super) fn gallery_card(app: &Mindfrei, ui: &mut Ui, k: &Tok, name: &str, st: &crate::model::MapStyle, on: bool, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    keytips::register(ui.ctx(), name, rect);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if on || resp.hovered() {
            p.rect_filled(rect, 5.0, if on { k.pressed } else { k.hover });
        }
        let prev = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, rect.height() - 26.0));
        style_thumb(app, p, prev, st);
        p.rect_stroke(prev, 4.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { k.accent } else { k.border }), StrokeKind::Outside);
        crate::app::syslook::tile_label(p, pos2(rect.center().x, rect.bottom() - 11.0), rect.width() - 6.0, crate::i18n::tr(name), 12.0, k.text);
    }
    resp
}

/// Gestaltung, die eine Designvorlage ergibt (wie `style.design`).
pub(super) fn design_style(base: &crate::model::MapStyle, d: &crate::theme::Design) -> crate::model::MapStyle {
    let mut st = base.clone();
    st.design = Some(d.edraw);
    st.palette = None;
    st.theme = Some(d.theme.to_string());
    st.shape = d.shape;
    st.line = d.line;
    st.rainbow = d.rainbow;
    st.colored_lines = d.colored_lines;
    st.background = None;
    let own = mindfrei_core::edraw::own::motif(d.edraw).is_some();
    st.texture = mindfrei_core::edraw::own::backdrop(d.edraw).then(|| "design".to_string());
    if own {
        st.gradient = None;
    }
    st.font = d.font.map(String::from);
    st.grid = false;
    st
}

pub(super) fn design_card(app: &Mindfrei, ui: &mut Ui, k: &Tok, d: &crate::theme::Design, on: bool, size: Vec2) -> egui::Response {
    let st = design_style(&app.s.map.style, d);
    let pal = mindfrei_core::edraw::design(d.edraw).and_then(|e| mindfrei_core::edraw::palette(e.palette)).map_or("", |p| p.name);
    let resp = gallery_card(app, ui, k, d.name, &st, on, size);
    use crate::i18n::tr;
    resp.tip(crate::i18n::trf("Design „{}“ – Farbschema „{}“", &[&tr(d.name), &tr(pal)]))
}
