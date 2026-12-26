//! „Fülleffekte“ der Seite: Verlauf, Struktur, Muster, Bild und handgezeichneter Stil auf je einer
//! Registerkarte, rechts eine Vorschau. Übernommen wird mit OK als ein Schritt.

use super::*;
use crate::app::ribbon::{ground_thumb, sample_map, map_thumb, Tok};
use crate::model::{Map, MapStyle, P_BG_IMAGE};
use mindfrei_core::edraw::own;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app) enum FillTab {
    Gradient,
    Texture,
    Pattern,
    Picture,
    Sketch,
}

impl FillTab {
    pub const ALL: [(FillTab, &'static str); 5] =
        [(FillTab::Gradient, "Graduell"), (FillTab::Texture, "Struktur"), (FillTab::Pattern, "Muster"), (FillTab::Picture, "Bild"), (FillTab::Sketch, "Handgezeichnet")];
}

#[derive(Clone, PartialEq, Debug)]
pub(in crate::app) struct FillLook {
    pub gradient: Option<String>,
    pub texture: Option<String>,
    /// eingebettetes Bild oder die eben gewählte Datei
    pub image: Option<String>,
    pub hand_drawn: bool,
    pub sketch: String,
}

type Named = (Option<&'static str>, &'static str);

const GRADIENTS: [Named; 6] = [(None, "Keiner"), (Some("#dbe7f5"), "Himmel"), (Some("#f5e6d3"), "Sand"), (Some("#dcefe0"), "Minze"), (Some("#eadcf2"), "Flieder"), (Some("#2a3140"), "Nacht")];
const TEXTURES: [Named; 4] = [(None, "Keines"), (Some("design"), "Vom Design"), (Some("paper"), "Papier"), (Some("linen"), "Leinen")];
const PATTERNS: [Named; 9] = [
    (None, "Keines"),
    (Some("dots"), "Punkte"),
    (Some("lines"), "Linien"),
    (Some("grid"), "Kästchen"),
    (Some("diagonal"), "Schräg"),
    (Some("waves"), "Wellen"),
    (Some("herringbone"), "Fischgrät"),
    (Some("triangles"), "Dreiecke"),
    (Some("crosses"), "Kreuze"),
];
const SKETCHES: [(&str, &str); 5] = [("solid", "Voll"), ("hachure", "Schraffur"), ("crosshatch", "Kreuzschraffur"), ("zigzag", "Zickzack"), ("dots", "Punkte")];

const TILE: Vec2 = vec2(92.0, 78.0);
const LEFT_W: f32 = 3.0 * TILE.x + 2.0 * 8.0;

impl FillLook {
    pub fn of(map: &Map) -> Self {
        let st = &map.style;
        FillLook {
            gradient: st.gradient.clone(),
            texture: st.texture.clone(),
            image: map.nodes[map.root].prop(P_BG_IMAGE).map(str::to_string),
            hand_drawn: st.hand_drawn,
            sketch: st.sketch_fill.clone().unwrap_or_else(|| "solid".into()),
        }
    }

    /// Registerkarte, auf der etwas eingestellt ist.
    pub fn tab(&self) -> FillTab {
        match self.texture.as_deref() {
            _ if self.image.is_some() => FillTab::Picture,
            Some("paper" | "linen" | "design") => FillTab::Texture,
            Some(_) => FillTab::Pattern,
            None if self.gradient.is_none() && self.hand_drawn => FillTab::Sketch,
            None => FillTab::Gradient,
        }
    }

    /// Parameter für `style.canvas`: nur Geändertes.
    pub fn params(&self, old: &FillLook) -> Option<Json> {
        let mut p = serde_json::Map::new();
        if self.gradient != old.gradient {
            p.insert("gradient".into(), json!(self.gradient));
        }
        if self.texture != old.texture {
            p.insert("texture".into(), json!(self.texture.as_deref().unwrap_or("none")));
        }
        if self.image != old.image {
            p.insert("image".into(), json!(self.image));
        }
        if self.hand_drawn != old.hand_drawn {
            p.insert("handDrawn".into(), json!(self.hand_drawn));
        }
        if self.sketch != old.sketch {
            p.insert("fill".into(), json!(self.sketch));
        }
        (!p.is_empty()).then_some(Json::Object(p))
    }

    fn style(&self, base: &MapStyle) -> MapStyle {
        MapStyle {
            gradient: self.gradient.clone(),
            texture: self.texture.clone(),
            hand_drawn: self.hand_drawn,
            sketch_fill: (self.sketch != "solid").then(|| self.sketch.clone()),
            ..base.clone()
        }
    }

    pub(super) fn ui(&mut self, app: &mut Mindfrei, ui: &mut Ui, tab: &mut FillTab) {
        let k = Tok::palette(ui.visuals().dark_mode);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            for (t, name) in FillTab::ALL {
                if syslook::page_tab(ui, &k, *tab == t, crate::i18n::trc("Füllung", name), 13.0) {
                    *tab = t;
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(LEFT_W, 262.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(vec2(LEFT_W, 262.0));
                match tab {
                    FillTab::Gradient => self.gradient_tab(app, ui, &k),
                    FillTab::Texture => self.pattern_tab(app, ui, &k, &TEXTURES),
                    FillTab::Pattern => self.pattern_tab(app, ui, &k, &PATTERNS),
                    FillTab::Picture => self.picture_tab(app, ui, &k),
                    FillTab::Sketch => self.sketch_tab(app, ui, &k),
                }
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(tr("Beispiel:"));
                let (r, _) = ui.allocate_exact_size(vec2(220.0, 160.0), Sense::hover());
                let mut m = sample_map(&self.style(&app.s.map.style));
                let root = m.root;
                m.nodes[root].set_prop(P_BG_IMAGE, self.image.as_deref());
                map_thumb(app, ui.painter(), r, &m);
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
            });
        });
    }

    fn gradient_tab(&mut self, app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
        let base = self.style(&app.s.map.style);
        let cur = self.gradient.clone();
        let hit = tiles(app, ui, k, &GRADIENTS, cur.as_deref(), |c| MapStyle { gradient: c.map(str::to_string), texture: None, ..base.clone() });
        if let Some(c) = hit {
            self.gradient = c.map(str::to_string);
        }
        ui.add_space(8.0);
        syslook::field_row(ui, |ui| {
            ui.label(tr("Farbe unten:"));
            color_list(app, ui, &mut self.gradient, "Keiner");
        });
    }

    fn pattern_tab(&mut self, app: &mut Mindfrei, ui: &mut Ui, k: &Tok, list: &[Named]) {
        let base = self.style(&app.s.map.style);
        // „Vom Design“ gibt es nur, wenn das Design einen eigenen Hintergrund hat
        let list: Vec<Named> = list.iter().copied().filter(|t| t.0 != Some("design") || base.design.is_some_and(own::backdrop)).collect();
        let cur = self.texture.clone();
        let hit = tiles(app, ui, k, &list, cur.as_deref(), |t| MapStyle { texture: t.map(str::to_string), gradient: None, ..base.clone() });
        if let Some(t) = hit {
            self.texture = t.map(str::to_string);
        }
    }

    fn picture_tab(&mut self, app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
        use crate::app::draw::Images as _;
        let (r, _) = ui.allocate_exact_size(vec2(LEFT_W, 190.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 4.0, k.input_bg, Stroke::new(1.0, k.border), StrokeKind::Inside);
        let shown = self.image.as_deref().and_then(|key| Some((app.images.size(key)?, app.images.texture(key)?)));
        match shown {
            Some(((w, h), tex)) if w > 0.0 && h > 0.0 => {
                let z = ((r.width() - 12.0) / w).min((r.height() - 12.0) / h);
                p.image(tex, Rect::from_center_size(r.center(), vec2(w, h) * z), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            _ => {
                p.text(r.center(), Align2::CENTER_CENTER, tr("Kein Bild ausgewählt"), egui::FontId::proportional(13.0), k.dim);
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Bild auswählen …")).clicked() {
                if let Some(f) = pick_picture() {
                    self.image = Some(f);
                }
            }
            if ui.button_if(gate(self.image.is_some(), "Es ist kein Bild ausgewählt"), "Bild entfernen").clicked() {
                self.image = None;
            }
        });
    }

    fn sketch_tab(&mut self, app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
        ui.gated(app.hand_drawn_gate(), "Handgezeichnet", |ui| ui.sys_checkbox(&mut self.hand_drawn, tr("Linien und Formen wie von Hand gezeichnet")));
        ui.add_space(6.0);
        ui.label(tr("Füllung von Hand"));
        let list = SKETCHES.map(|(id, name)| (Some(id), name));
        let base = MapStyle { hand_drawn: true, ..self.style(&app.s.map.style) };
        let cur = self.hand_drawn.then(|| self.sketch.clone());
        // die Füllung zeigt sich nur an Themen: Kacheln mit der Beispiel-Map
        for row in list.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (id, name) in row {
                    let st = MapStyle { sketch_fill: id.filter(|f| *f != "solid").map(str::to_string), ..base.clone() };
                    let r = tile(ui, k, name, cur.as_deref() == *id, |p, r| map_thumb(app, p, r, &sample_map(&st)));
                    if r.clicked() {
                        self.hand_drawn = true;
                        self.sketch = id.unwrap_or("solid").to_string();
                    }
                }
            });
        }
    }
}

/// Kachel mit Vorschau und Name darunter; die gewählte ist umrandet.
fn tile(ui: &mut Ui, k: &Tok, name: &str, on: bool, paint: impl FnOnce(&egui::Painter, Rect)) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(TILE, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, trc("Füllung", name)));
    if ui.is_rect_visible(r) {
        let view = Rect::from_min_max(r.min + vec2(2.0, 2.0), r.max - vec2(2.0, 20.0));
        paint(ui.painter(), view);
        let line = if on { Stroke::new(2.0, k.accent) } else { Stroke::new(1.0, if resp.hovered() { k.dim } else { k.border }) };
        ui.painter().rect_stroke(view, 3.0, line, StrokeKind::Outside);
        syslook::tile_label(ui.painter(), pos2(r.center().x, r.bottom() - 9.0), r.width(), trc("Füllung", name), 12.0, k.text);
    }
    resp
}

fn tiles(app: &Mindfrei, ui: &mut Ui, k: &Tok, list: &[Named], cur: Option<&str>, style: impl Fn(Option<&'static str>) -> MapStyle) -> Option<Option<&'static str>> {
    let mut hit = None;
    for row in list.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (id, name) in row {
                if tile(ui, k, name, cur == *id, |p, r| ground_thumb(app, p, r, &style(*id))).clicked() {
                    hit = Some(*id);
                }
            }
        });
    }
    hit
}

fn pick_picture() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::FileDlg::new().add_filter(tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp"]).pick_file().map(|f| f.to_string_lossy().into_owned())
    }
    #[cfg(target_arch = "wasm32")]
    None
}
