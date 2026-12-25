//! Fertige Zeichnung der Arbeitsfläche. Solange sich an der Map nichts ändert, kommt sie als
//! Dreiecke aus dem letzten Bild: Zeigen, Menüs, Eingaben und Verschieben zeichnen dann keinen
//! Punkt neu. Beim Zoomen wird sie so lange nur vergrößert, bis der Zoom steht.

use super::*;
use egui::emath::TSTransform;
use egui::epaint::{Mesh, Primitive};
use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// So weit über den Rand (pt) reicht die Zeichnung, wenn die Ansicht verschoben wird.
const ROAM: f32 = 240.0;
/// So stark wird eine Zeichnung beim Zoomen höchstens vergrößert oder verkleinert (Faktor).
const STRETCH: f32 = 1.2;

/// Alles, wovon die Zeichnung außer ihrer Lage abhängt.
#[derive(PartialEq)]
pub(super) struct Key {
    look: Look,
    area: Rect,
    on: Rect,
    theme: Theme,
    selected: Option<NodeId>,
    multi: std::collections::HashSet<NodeId>,
    hits: Vec<NodeId>,
    sel_arrow: Option<usize>,
    /// Punkte, deren Klappzeichen unter dem Zeiger erscheint
    hover: Vec<NodeId>,
    cell: Option<(NodeId, usize, usize)>,
    images: (usize, Option<String>, Option<std::path::PathBuf>),
    language: &'static str,
    /// Fälligkeiten hängen am Tag
    day: i64,
}

/// Was gezeichnet ist.
#[derive(PartialEq)]
enum Look {
    /// Die Map mit dem Maßstab des Bildschirms: Jede Änderung ergibt eine neue Anordnung (siehe `cached_layout`).
    Map(Same<Layout>, Same<Lines>),
    /// Hintergrund und Raster: Gestaltung der Map, Hintergrundbild, Maßstab des Bildschirms
    Ground(Box<crate::model::MapStyle>, Option<String>, f32),
}

/// Dasselbe Stück Speicher. Es bleibt belegt, solange der Schlüssel lebt, die Adresse ist also eindeutig.
struct Same<T>(Rc<T>);

impl<T> PartialEq for Same<T> {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

/// Stand der Schrifttextur: ihre Größe (über die Lage einer festen Scheibe darin) und Füllung. Wird sie
/// größer oder neu begonnen, stimmen fertige Dreiecke mit Text nicht mehr.
#[derive(Clone, Copy, PartialEq, Default)]
struct Atlas {
    size: [u32; 2],
    fill: f32,
}

impl Atlas {
    fn of(ctx: &egui::Context) -> Atlas {
        let dot = egui::epaint::ClippedShape::new(Rect::EVERYTHING, egui::Shape::circle_filled(Pos2::ZERO, 1.0, Color32::WHITE));
        let mut size = [0.0f32; 2];
        for p in ctx.tessellate(vec![dot], ctx.pixels_per_point()) {
            if let Primitive::Mesh(m) = p.primitive {
                size = m.vertices.iter().fold(size, |s, v| [s[0].max(v.uv.x), s[1].max(v.uv.y)]);
            }
        }
        Atlas { size: size.map(f32::to_bits), fill: ctx.fonts(|f| f.font_atlas_fill_ratio()) }
    }

    /// Gelten Dreiecke aus dem Stand `then` noch?
    fn still_holds(self, then: Atlas) -> bool {
        self.size == then.size && self.fill >= then.fill
    }
}

struct Still {
    key: Option<Key>,
    origin: Pos2,
    z: f32,
    /// Lage und Zoom, in denen die Trefferflächen der Symbole gerade stehen
    hits_at: (Pos2, f32),
    /// Fläche, auf der alles gezeichnet ist
    clip: Rect,
    pass: u64,
    atlas: Atlas,
    meshes: Vec<(Rect, Arc<Mesh>)>,
}

impl Default for Still {
    fn default() -> Self {
        Still { key: None, origin: Pos2::ZERO, z: 1.0, hits_at: (Pos2::ZERO, 1.0), clip: Rect::NOTHING, pass: 0, atlas: Atlas::default(), meshes: Vec::new() }
    }
}

/// Die beiden Zeichnungen der Arbeitsfläche.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    /// Hintergrund und Raster
    Ground,
    /// Äste, Punkte, Beziehungen
    Map,
}

pub(super) struct Stills {
    pub(super) on: bool,
    ground: RefCell<Still>,
    map: RefCell<Still>,
    zoom: Cell<f32>,
    /// der Zoom hat sich seit dem letzten Bild geändert
    zooming: Cell<bool>,
    /// so oft kam eine Zeichnung fertig
    #[cfg(test)]
    pub(super) reused: Cell<u32>,
}

impl Default for Stills {
    fn default() -> Self {
        // Tests lesen die einzelnen Formen und Texte des Bildes
        Stills { on: !cfg!(test), ground: Default::default(), map: Default::default(), zoom: Cell::new(0.0), zooming: Cell::new(false), #[cfg(test)] reused: Cell::new(0) }
    }
}

impl Stills {
    /// Mitte der Map auf ganzen Bildpunkten: So bleibt die Zeichnung beim Verschieben dieselbe. Beim
    /// Zoomen nicht, sonst wackelt sie.
    pub(super) fn settle(&self, painter: &egui::Painter, origin: Pos2, zoom: f32) -> Pos2 {
        self.zooming.set(self.zoom.replace(zoom) != zoom);
        if self.on && !self.zooming.get() {
            let ppp = painter.ctx().pixels_per_point();
            return ((origin.to_vec2() * ppp).round() / ppp).to_pos2();
        }
        origin
    }

    /// Im nächsten Bild alles neu zeichnen.
    #[cfg(test)]
    pub(super) fn forget(&self) {
        self.ground.take();
        self.map.take();
    }

    /// Zeichnet mit `draw(Stift, Ausschnitt)` oder nimmt das Ergebnis vom letzten Mal. `key` = `None`:
    /// in Bewegung, immer neu zeichnen. `roam`: Alles wandert mit `origin`, nichts hängt am Fenster.
    pub(super) fn paint(&self, painter: &egui::Painter, part: Part, key: Option<Key>, (origin, z): (Pos2, f32), roam: bool, draw: &dyn Fn(&egui::Painter, Rect)) {
        let mut still = if part == Part::Map { &self.map } else { &self.ground }.borrow_mut();
        let Some(key) = key.filter(|_| self.on) else {
            *still = Still::default();
            return draw(painter, painter.clip_rect());
        };
        let ctx = painter.ctx();
        let (pass, atlas) = (ctx.cumulative_pass_nr(), Atlas::of(ctx));
        let same = still.key.as_ref() == Some(&key) && still.pass + 1 >= pass && atlas.still_holds(still.atlas);
        let ppp = ctx.pixels_per_point();
        let whole = |v: f32| ((v * ppp).round() - v * ppp).abs() < 0.02;
        let (by, grown) = (origin - still.origin, z / still.z);
        // so liegt die alte Zeichnung jetzt
        let to = TSTransform { scaling: grown, translation: origin.to_vec2() - still.origin.to_vec2() * grown };
        let fits = if grown != 1.0 {
            // unscharf ist sie nur, solange der Zoom läuft; danach wird frisch gezeichnet
            part == Part::Map && self.zooming.get() && (1.0 / STRETCH..=STRETCH).contains(&grown)
        } else {
            by == Vec2::ZERO || (roam && whole(by.x) && whole(by.y))
        };
        let covers = (to * still.clip).expand(0.01).contains_rect(painter.clip_rect());
        if same && fits && covers {
            #[cfg(test)]
            self.reused.set(self.reused.get() + 1);
            for (clip, mesh) in &still.meshes {
                let mesh = if to == TSTransform::IDENTITY {
                    mesh.clone()
                } else {
                    let mut m = Mesh::clone(mesh);
                    m.transform(to);
                    Arc::new(m)
                };
                painter.with_clip_rect((to * *clip).intersect(painter.clip_rect())).add(egui::Shape::Mesh(mesh));
            }
            if part == Part::Map {
                let (at, was) = still.hits_at;
                let k = z / was;
                draw::move_hits(TSTransform { scaling: k, translation: origin.to_vec2() - at.to_vec2() * k });
            }
            if grown != 1.0 {
                ctx.request_repaint();
            }
            (still.pass, still.atlas, still.hits_at) = (pass, atlas, (origin, z));
            return;
        }
        // schon wieder verschoben oder gezoomt: gleich ein Stück mehr zeichnen, dann reicht es für die
        // nächsten Bilder
        let moving = if self.zooming.get() { part == Part::Map } else { roam && by != Vec2::ZERO && whole(by.x) && whole(by.y) };
        // beim Vergrößern reicht, was schon zu sehen ist
        let margin = if same && moving && grown <= 1.0 { ROAM } else { 0.0 };
        let clip = painter.clip_rect().expand(margin);
        let scratch = egui::LayerId::new(egui::Order::Background, egui::Id::unique("pj_still"));
        let mut wide = painter.clone().with_layer_id(scratch);
        wide.set_clip_rect(clip);
        draw(&wide, clip);
        let shapes = ctx.graphics_mut(|g| {
            let list = g.entry(scratch);
            let mut out = Vec::with_capacity(list.next_idx().0);
            for i in 0..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |s| out.push(std::mem::replace(s, egui::epaint::ClippedShape::new(Rect::NOTHING, egui::Shape::Noop))));
            }
            *list = Default::default();
            out
        });
        let meshes: Vec<(Rect, Arc<Mesh>)> = ctx.tessellate(shapes, ppp).into_iter().filter_map(|p| if let Primitive::Mesh(m) = p.primitive { Some((p.clip_rect, Arc::new(m))) } else { None }).collect();
        for (clip, mesh) in &meshes {
            painter.with_clip_rect(clip.intersect(painter.clip_rect())).add(egui::Shape::Mesh(mesh.clone()));
        }
        // beim Zeichnen können neue Zeichen dazugekommen sein
        *still = Still { key: Some(key), origin, z, hits_at: (origin, z), clip, pass, atlas: Atlas::of(ctx), meshes };
    }

    /// Nach dem ganzen Bild: Wuchs die Schrifttextur erst nach der Map, wird das Bild noch einmal
    /// aufgebaut, bevor es jemand sieht.
    pub(super) fn check(&self, ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        let used: Vec<Atlas> = [&self.ground, &self.map].iter().map(|s| s.borrow()).filter(|s| s.key.is_some() && s.pass == pass).map(|s| s.atlas).collect();
        if !used.is_empty() {
            let now = Atlas::of(ctx);
            if used.iter().any(|a| a.size != now.size) {
                ctx.request_discard("Schrifttextur gewachsen");
            }
        }
    }
}

impl Mindfrei {
    /// Wovon die Zeichnung der Arbeitsfläche abhängt; `on` ist die Fläche, auf der sie liegt.
    pub(super) fn still_key(&self, layout: &Rc<Layout>, lines: &Rc<Lines>, (area, on): (Rect, Rect), theme: &Theme, hover: Option<Pos2>, origin: Pos2) -> Key {
        let hover = hover.map_or(Vec::new(), |h| {
            let near = |p: &&layout::Placed| {
                let n = &self.s.map.nodes[p.id];
                let r = &p.rect;
                !n.children.is_empty() && !n.folded && p.id != layout.root && Rect::from_min_size(origin + vec2(r.x, r.y) * self.zoom, vec2(r.w, r.h) * self.zoom).expand(14.0).contains(h)
            };
            layout.placed.iter().filter(near).map(|p| p.id).collect()
        });
        Key {
            look: Look::Map(Same(layout.clone()), Same(lines.clone())),
            area,
            on,
            theme: theme.clone(),
            selected: (!self.no_topic()).then_some(self.s.sel),
            multi: self.multi.clone(),
            hits: self.hits.clone(),
            sel_arrow: self.sel_arrow,
            hover,
            cell: draw::open_cell(),
            images: self.images_now(),
            language: crate::i18n::current().code,
            day: crate::model::today_day(),
        }
    }

    /// Wovon Hintergrund und Raster auf der Fläche `on` abhängen: weder von Punkten noch von der Auswahl.
    pub(super) fn ground_key(&self, (area, on): (Rect, Rect), theme: &Theme, ppp: f32) -> Key {
        let picture = self.s.map.nodes[self.s.map.root].prop(crate::model::P_BG_IMAGE).map(str::to_string);
        Key {
            look: Look::Ground(Box::new(self.s.map.style.clone()), picture, ppp),
            area,
            on,
            theme: theme.clone(),
            selected: None,
            multi: Default::default(),
            hits: Vec::new(),
            sel_arrow: None,
            hover: Vec::new(),
            cell: None,
            images: self.images_now(),
            language: "",
            day: 0,
        }
    }

    fn images_now(&self) -> (usize, Option<String>, Option<std::path::PathBuf>) {
        (self.images.entries.borrow().len(), self.images.derived.borrow().back().cloned(), self.images.base.borrow().clone())
    }
}
