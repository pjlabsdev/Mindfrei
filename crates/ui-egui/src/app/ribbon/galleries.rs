//! Design- und Farbgalerien.

use crate::app::syslook::SysUi as _;
use super::*;

/// Größe einer Karte in den Galerien „Alle Designs“ und „Farben“.
pub(super) const GALLERY_CARD: Vec2 = vec2(124.0, 100.0);

/// Karten einer Galerie in Gruppen, `per` je Zeile, mit Überschriften – gemeinsamer Aufbau von
/// „Alle Designs“, „Farben“ und „Anordnungen“.
pub(super) fn gallery_grid<T>(ui: &mut Ui, k: &Tok, id: &str, per: usize, groups: &[(&str, Vec<T>)], mut card: impl FnMut(&mut Ui, &T) -> bool) -> Option<usize> {
    let mut picked = None;
    let mut n = 0;
    // so hoch, wie unter dem Menüband Platz ist: erst dann rollen
    let room = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 16.0).clamp(80.0, 720.0);
    egui::ScrollArea::vertical().id_salt(id).max_height(room).min_scrolled_height(room).show(ui, |ui| {
        for (g, items) in groups {
            if items.is_empty() {
                continue;
            }
            // Überschrift als graues Band wie in den Galerien von Word
            ui.add_space(3.0);
            crate::app::sheet_ui::office::band(ui, k, crate::i18n::tr(g));
            ui.add_space(3.0);
            egui::Grid::new((id, *g)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for (i, it) in items.iter().enumerate() {
                    if card(ui, it) {
                        picked = Some(n);
                    }
                    n += 1;
                    if (i + 1) % per == 0 {
                        ui.end_row();
                    }
                }
            });
        }
    });
    picked
}

/// „Alle Designs“: gespeicherte Designs, dann die Vorlagen (Kreativ, Business, Projektmanagement, Klassisch).
pub(super) fn design_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let designs = crate::theme::designs();
    let cur = app.current_design();
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Designvorlagen"));
    // eigene Designs: gespeicherte Gestaltung der ganzen Map
    crate::app::sheet_ui::office::band(ui, k, crate::i18n::tr("Eigene Designs"));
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
    ui.add_space(4.0);
    crate::app::syslook::field_row(ui, |ui| {
        ui.add_space(8.0);
        crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut app.design_name).hint_text(crate::i18n::tr("Name")).desired_width(150.0)));
        let name = app.design_name.trim().to_string();
        if ui.button_if(gate(!name.is_empty(), "Zuerst einen Namen eingeben"), "Aktuelles Design speichern").clicked() {
            let st = app.s.map.style.encode();
            app.designs.retain(|d| d.0 != name);
            app.designs.push((name, st));
            app.design_name.clear();
        }
    });
    ui.separator();
    let groups: Vec<(&str, Vec<&crate::theme::Design>)> = ["Kreativ", "Business", "Projektmanagement", "Klassisch"].iter().map(|g| (*g, designs.iter().filter(|d| d.group == *g).collect())).collect();
    let all: Vec<&crate::theme::Design> = groups.iter().flat_map(|(_, v)| v.iter().copied()).collect();
    let picked = gallery_grid(ui, k, "designs", 5, &groups, |ui, d| {
        let r = design_card(app, ui, k, d, cur.as_deref() == Some(d.name), GALLERY_CARD);
        if r.hovered() {
            app.offer_map("style.design", serde_json::json!({"name": d.name}));
        }
        r.clicked()
    });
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
    crate::app::syslook::menu_body(ui, |ui| {
        ui.label(RichText::new(crate::i18n::tr("Nur die Farben wechseln – Formen und Linien bleiben")).small().color(k.dim));
        let auto_label = if design.is_some() { "Farbschema des Designs" } else { "Automatisch (hell/dunkel wie die Arbeitsfläche)" };
        if ui.sys_radio(st.palette.is_none() && (design.is_some() || st.theme.is_none()), crate::i18n::tr(auto_label)).clicked() {
            if design.is_some() {
                app.exec("style.palette", serde_json::json!({"name": null}));
            } else {
                app.exec("style.set", serde_json::json!({"theme": null}));
            }
        }
    });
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
    gallery_grid(ui, k, "colors", 5, &groups, |ui, it| match it {
        Item::Pal(p) => {
            let mut s2 = st.clone();
            s2.palette = Some(p.id);
            let on = cur_pal == Some(p.id) && (design.is_some() || st.palette.is_some());
            let r = gallery_card(app, ui, k, p.name, &s2, on, GALLERY_CARD).tip(crate::i18n::trf("Farbschema „{}“", &[&crate::i18n::tr(p.name)]));
            if r.hovered() {
                app.offer_map("style.palette", serde_json::json!({"name": p.name}));
            }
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
            if r.hovered() {
                app.offer_map("style.set", serde_json::json!({"theme": n}));
            }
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
    map_thumb(app, p, rect, &sample_map(st));
}

/// Kleine Beispiel-Map in dieser Gestaltung.
pub(crate) fn sample_map(st: &crate::model::MapStyle) -> crate::model::Map {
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
    m
}

/// Nur die Seite ohne Map: Farbe, Verlauf, Muster und Bild.
pub(crate) fn ground_thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, st: &crate::model::MapStyle) {
    thumb(app, p, rect, &sample_map(st), true);
}

/// Hochkant liegendes Blatt mit Wasserzeichen.
pub(crate) fn watermark_thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, text: &str, look: &mindfrei_core::watermark::WatermarkLook) {
    let mut st = app.s.map.style.clone();
    (st.watermark, st.watermark_look) = (None, Default::default());
    let theme = app.style_theme(&st);
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    p.rect_filled(rect, 0.0, theme.background);
    let mut pen = draw::EguiPen { painter: &p };
    let text_w = |s: &str, size: f32, bold: bool| app.widths.width(&p, s, size, bold);
    // Maßstab eines A4-Blatts
    draw::watermark_on(&mut pen, &text_w, rect, rect.width() / 595.0, text, look, &theme);
}

/// Kleine Vorschau einer ganzen Map (Vorlagen, Designs), gezeichnet wie auf der Arbeitsfläche.
pub(crate) fn map_thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, m: &crate::model::Map) {
    thumb(app, p, rect, m, false);
}

/// `ground`: nur den Hintergrund zeichnen, in natürlicher Größe.
fn thumb(app: &Mindfrei, p: &egui::Painter, rect: Rect, m: &crate::model::Map, ground: bool) {
    Shot::new(app, p, m.clone()).paint(app, p, rect, ground);
}

/// Eine fertig angeordnete Map für Vorschaubilder.
pub(crate) struct Shot {
    map: crate::model::Map,
    lines: std::collections::HashMap<crate::model::NodeId, Vec<String>>,
    layout: crate::layout::Layout,
}

impl Shot {
    pub(crate) fn new(app: &Mindfrei, p: &egui::Painter, map: crate::model::Map) -> Shot {
        let lines = (0..map.nodes.len()).map(|i| (i, vec![map.nodes[i].text.clone()])).collect();
        Shot::with_lines(app, p, map, lines)
    }

    /// Mit umbrochenen Texten wie auf der Arbeitsfläche, für Mindmaps mit langen Texten.
    pub(crate) fn wrapped(app: &Mindfrei, p: &egui::Painter, map: crate::model::Map) -> Shot {
        let mut lines = std::collections::HashMap::new();
        let mut stack = vec![(map.root, 0)];
        while let Some((id, d)) = stack.pop() {
            let n = &map.nodes[id];
            if !n.folded {
                stack.extend(n.children.iter().map(|&c| (c, d + 1)));
            }
            let text = map.number(id).filter(|_| map.style.numbering).map_or_else(|| n.text.clone(), |nr| format!("{nr}  {}", n.text));
            let (font, size, bold) = (draw::node_font_family(&map, id), draw::node_font(&map, id, d), draw::is_bold(&map, id, d));
            let _spaced = draw::Spaced::new(draw::node_lettering(&map, id, d));
            lines.insert(id, draw::wrap_text(&text, draw::wrap_width(&map, id, d), &|s| app.widths.width_in(p, font, s, size, bold)));
        }
        Shot::with_lines(app, p, map, lines)
    }

    fn with_lines(app: &Mindfrei, p: &egui::Painter, map: crate::model::Map, lines: std::collections::HashMap<crate::model::NodeId, Vec<String>>) -> Shot {
        use crate::model::NodeId;
        let m = &map;
        let tw = |s: &str, size: f32, bold: bool| app.widths.width(p, s, size, bold);
        let none = Vec::new();
        let measure = |id: NodeId, d: usize| draw::measure(m, id, d, lines.get(&id).unwrap_or(&none), &tw, &app.images);
        let callout_w = |s: &str| tw(s, 12.5, false);
        let layout = crate::layout::compute_measured(m, m.root, m.style.layout, &measure, &callout_w);
        Shot { map, lines, layout }
    }

    /// Zeichnet die Map eingepasst in `rect`.
    pub(crate) fn paint(&self, app: &Mindfrei, p: &egui::Painter, rect: Rect, ground: bool) {
        let Shot { map: m, lines, layout } = self;
        let theme = app.style_theme(&m.style);
        let tw = |s: &str, size: f32, bold: bool| app.widths.width(p, s, size, bold);
        let b = layout.bounds;
        let pad = 6.0;
        let z = ((rect.width() - 2.0 * pad) / b.w.max(1.0)).min((rect.height() - 2.0 * pad) / b.h.max(1.0));
        let z = if ground { 0.6 } else { z };
        let origin = rect.center() - vec2((b.x + b.w / 2.0) * z, (b.y + b.h / 2.0) * z);
        let lines_fn = |id: crate::model::NodeId| lines.get(&id).cloned().unwrap_or_default().into();
        let none = std::collections::HashSet::new();
        let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
        p.rect_filled(rect, 4.0, theme.background);
        let scene = draw::Scene {
            map: m,
            layout,
            theme: &theme,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: None,
            multi: &none,
            images: &app.images,
            clip: ground.then_some(rect),
            hits: &none,
            sel_arrow: None,
            hover: None,
            ui: false,
            show: Default::default(),
        };
        let mut pen = draw::EguiImagePen { painter: &p, images: &app.images };
        if ground {
            // zarte Muster mehrfach übereinander, sonst sind sie in der kleinen Kachel kaum zu erkennen
            for _ in 0..if m.style.gradient.is_none() { 4 } else { 1 } {
                scene.backdrop(&mut pen, None);
            }
        } else {
            scene.draw(&mut pen);
        }
    }
}

/// Karte einer Galerie (Design oder Farben): Vorschau oben, Name darunter.
pub(super) fn gallery_card(app: &Mindfrei, ui: &mut Ui, k: &Tok, name: &str, st: &crate::model::MapStyle, on: bool, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    keytips::register(ui.ctx(), crate::i18n::tr(name), rect);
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
    st.main_shape = None;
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
