//! Seitenansicht auf den Seiten Exportieren und Drucken: genau das, was in die Datei bzw. aufs
//! Papier kommt. Gezeichnet wird im Hintergrund, damit die Auswahl flüssig bleibt.

use super::*;
#[cfg(not(target_arch = "wasm32"))]
use crate::app::output::{cuts, Cut};
use crate::i18n::tr;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Receiver};

#[derive(Default)]
pub struct Preview {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Inner,
}

impl Preview {
    pub(in crate::app) fn error(&self) -> Option<&str> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.inner.error.as_deref();
        #[cfg(target_arch = "wasm32")]
        None
    }

    /// Welches Blatt in welcher Größe zu sehen ist; steht so im Protokoll.
    pub(in crate::app) fn view(&self) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.inner.pages.is_empty() {
            let zoom = self.inner.zoom.map_or_else(|| tr("An das Fenster anpassen").into(), |z| format!("×{}", crate::i18n::number(z.into(), 2)));
            return format!("{}, {zoom}", crate::i18n::trf("{} von {}", &[&(self.inner.at + 1), &self.inner.pages.len()]));
        }
        "–".into()
    }
}

/// Was gezeichnet ist oder wird: Blatt und Bildpunkte.
#[cfg(not(target_arch = "wasm32"))]
type Shot = (usize, (u32, u32));

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Inner {
    /// wovon die Seiten abhängen; ändert es sich, wird neu gezeichnet
    key: Option<(u64, bool)>,
    /// die Blätter bzw. Bilder
    pages: Vec<Cut>,
    error: Option<String>,
    at: usize,
    /// Punkte des Bildschirms je Einheit des Blatts; `None` = an das Fenster angepasst
    zoom: Option<f32>,
    /// Rest des Mausrads bis zum nächsten Blatt
    wheel: f32,
    /// letztes fertiges Bild; bleibt stehen, bis das nächste fertig ist
    shown: Option<(Option<Shot>, egui::TextureHandle)>,
    job: Option<(Shot, Receiver<Option<egui::ColorImage>>)>,
}

/// Prüfsumme von allem, was sich bei offener Seite ändern kann.
#[cfg(not(target_arch = "wasm32"))]
fn key_of(app: &Mindfrei, sel: &crate::export::Selection) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    sel.hash(&mut h);
    // solange die Seite offen ist, ändert sich an der Map nur die Seiteneinrichtung
    let m = &app.s.map;
    (&m.style.page, m.page_index, app.s.revision(), app.theme).hash(&mut h);
    app.canvas_dark().hash(&mut h);
    h.finish()
}

#[cfg(not(target_arch = "wasm32"))]
fn raster(svg: &str, room: (u32, u32)) -> Option<egui::ColorImage> {
    let tree = svg_tree(svg).ok()?;
    let size = tree.size();
    let z = (room.0 as f32 / size.width().max(1.0)).min(room.1 as f32 / size.height().max(1.0));
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() * z).ceil().max(1.0) as u32, (size.height() * z).ceil().max(1.0) as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(z, z), &mut pm.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data()))
}

/// Kleinster und größter Zoom der Vorschau (1 = Originalgröße)
#[cfg(not(target_arch = "wasm32"))]
const ZOOM: std::ops::RangeInclusive<f32> = 0.1..=5.0;
/// So weit dreht das Mausrad je Blatt; eine Raste sind meist 40 bis 50 Punkte
#[cfg(not(target_arch = "wasm32"))]
const WHEEL: f32 = 40.0;
/// Freier Streifen um das Blatt
#[cfg(not(target_arch = "wasm32"))]
const AIR: f32 = 24.0;
/// So viele Bildpunkte hat ein Vorschaubild höchstens; darüber wird es weicher statt langsam.
#[cfg(not(target_arch = "wasm32"))]
const MOST: f32 = 24.0e6;

/// Vorschau in `size` mit Blättern wie in Office. `paged`: Blätter (PDF, Druck), sonst das Bild.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn preview(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, size: Vec2, paged: bool) {
    let sel = app.export_selection();
    let key = sel.as_ref().ok().map(|s| (key_of(app, s), paged));
    if key.is_none() || app.export_preview.inner.key != key {
        let (pages, error) = match sel.and_then(|s| app.drawn(&s, paged)) {
            Ok(v) => (v.into_iter().flat_map(cuts).collect(), None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let p = &mut app.export_preview.inner;
        // das alte Bild bleibt stehen, bis das neue fertig ist
        let shown = p.shown.take().map(|(_, t)| (None, t));
        *p = Inner { key, at: p.at.min(Vec::len(&pages).saturating_sub(1)), zoom: p.zoom, wheel: 0.0, shown: shown.filter(|_| error.is_none()), error, pages, job: None };
    }
    let p = &mut app.export_preview.inner;
    let room = size - vec2(0.0, 32.0);
    // Originalgröße: Blätter rechnen in 1/72 Zoll, der Bildschirm in 1/96
    let full = if paged { 96.0 / 72.0 } else { 1.0 };
    let page = p.pages.get(p.at).and_then(Cut::size).map_or(vec2(595.0, 842.0), Vec2::from);
    let fit = ((room.x - AIR) / page.x).min((room.y - AIR) / page.y).max(0.001);
    let z = p.zoom.unwrap_or(fit);
    if let Some((shot, rx)) = &p.job {
        match rx.try_recv() {
            Ok(img) => {
                let shot = *shot;
                p.shown = img.map(|img| (Some(shot), ui.ctx().load_texture("export_preview", img, egui::TextureOptions::LINEAR)));
                p.job = None;
                if p.shown.is_none() {
                    p.error = Some(tr("Die Vorschau lässt sich nicht zeichnen").into());
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => p.job = None,
        }
    }
    let dots = page * z * ui.ctx().pixels_per_point();
    let dots = dots * (MOST / (dots.x * dots.y).max(1.0)).sqrt().min(1.0);
    // lange Blätter (Gantt): keine Seite länger, als die Grafikkarte ein Bild annimmt
    let side = ui.input(|i| i.max_texture_side).saturating_sub(2).max(50) as f32;
    let dots = dots * (side / dots.max_elem().max(1.0)).min(1.0);
    let want: Shot = (p.at, (dots.x.max(50.0) as u32, dots.y.max(50.0) as u32));
    // ein Bild nach dem anderen: Beim Zoomen sollen sich keine Aufträge stauen
    if let (Some(cut), None, true, true) = (p.pages.get(p.at), &p.error, p.job.is_none(), p.shown.as_ref().and_then(|s| s.0) != Some(want)) {
        let (tx, rx) = channel();
        let (cut, wake) = (cut.clone(), crate::app::windows::waker(ui.ctx()));
        let _work = std::thread::spawn(move || {
            let _ = tx.send(raster(&cut.svg(), want.1));
            wake();
        });
        // Bilder und Klicktests sollen nicht vom Tempo des Rechners abhängen
        #[cfg(test)]
        let _ = _work.join();
        p.job = Some((want, rx));
    }
    ui.vertical(|ui| {
        let (area, _) = ui.allocate_exact_size(room, Sense::hover());
        ui.painter().rect_filled(area, 4.0, k.window);
        if let Some(e) = &p.error {
            let painter = ui.painter();
            let g = painter.layout(crate::i18n::tr_dyn(e), FontId::proportional(14.0), k.dim, area.width() - 40.0);
            painter.galley(area.center() - g.size() / 2.0, g, k.dim);
        } else if let Some((_, tex)) = &p.shown {
            let paint = |ui: &Ui, r: Rect| {
                // noch das Bild eines anderen Blatts: nicht verzerren
                let s = tex.resolution_vec2();
                let r = Rect::from_center_size(r.center(), s * (r.width() / s.x).min(r.height() / s.y));
                let painter = ui.painter();
                painter.rect_filled(r.translate(vec2(2.0, 3.0)), 0.0, Color32::from_black_alpha(45));
                painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
            };
            if p.zoom.is_none() {
                paint(ui, Rect::from_center_size(area.center(), page * z));
            } else {
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
                egui::ScrollArea::both().id_salt("pj_preview").auto_shrink([false, false]).scroll_source(egui::scroll_area::ScrollSource::ALL).show(&mut inner, |ui| {
                    let (r, _) = ui.allocate_exact_size((page * z + Vec2::splat(AIR)).max(ui.available_size()), Sense::hover());
                    paint(ui, Rect::from_center_size(r.center(), page * z));
                });
            }
        } else if p.job.is_some() {
            // die erste Vorschau liest die Schriften des Systems, das kann eine Sekunde dauern
            let at = Rect::from_center_size(area.center(), vec2(28.0, 28.0));
            crate::app::syslook::spinner(&mut ui.new_child(egui::UiBuilder::new().max_rect(at)), 28.0);
        }
        // Strg bzw. ⌘ und Mausrad (oder zwei Finger) über dem Blatt
        let pinch = ui.input(|i| i.zoom_delta());
        if ui.rect_contains_pointer(area) && (pinch - 1.0).abs() > 1e-3 {
            p.zoom_to(crate::app::notch::zoomed(ui.ctx(), z / full).unwrap_or(z / full * pinch), full);
        }
        p.turn(ui, area);
        bar(p, ui, k, room, page, z, full);
    });
}

#[cfg(not(target_arch = "wasm32"))]
impl Inner {
    fn zoom_to(&mut self, z: f32, full: f32) {
        self.zoom = Some(z.clamp(*ZOOM.start(), *ZOOM.end()) * full);
    }

    /// Blättern wie in Word: Bild auf/ab, Strg+Pos1/Ende und das Mausrad über dem ganzen Blatt.
    fn turn(&mut self, ui: &Ui, area: Rect) {
        let last = self.pages.len().saturating_sub(1);
        if last == 0 || ui.ctx().text_edit_focused() || egui::Popup::is_any_open(ui.ctx()) {
            return;
        }
        let hit = |m, k| ui.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::NONE, Key::PageDown) {
            self.at += 1;
        } else if hit(Modifiers::NONE, Key::PageUp) {
            self.at = self.at.saturating_sub(1);
        } else if hit(Modifiers::COMMAND, Key::Home) {
            self.at = 0;
        } else if hit(Modifiers::COMMAND, Key::End) {
            self.at = last;
        }
        // vergrößert verschiebt das Mausrad das Blatt
        if self.zoom.is_none() && ui.rect_contains_pointer(area) {
            self.wheel += ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            while self.wheel.abs() >= WHEEL {
                self.at = if self.wheel < 0.0 { self.at + 1 } else { self.at.saturating_sub(1) };
                self.wheel -= WHEEL.copysign(self.wheel);
            }
        }
        self.at = self.at.min(last);
    }
}

/// Unter dem Blatt wie in Word: blättern links, Zoom rechts.
#[cfg(not(target_arch = "wasm32"))]
fn bar(p: &mut Inner, ui: &mut Ui, k: &Tok, room: Vec2, page: Vec2, z: f32, full: f32) {
    use crate::app::ribbon::small;
    ui.spacing_mut().item_spacing.y = 4.0;
    let n = p.pages.len();
    if n == 0 {
        return;
    }
    ui.allocate_ui_with_layout(vec2(room.x, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if n > 1 {
            if small(ui, k, Icon::Previous, "", "Vorige Seite", false, gate(p.at > 0, "Das ist die erste Seite")).clicked() {
                p.at -= 1;
            }
            // die Zahl lässt sich wie in Word auch eintippen
            let mut at = p.at + 1;
            let r = crate::app::syslook::spin(ui, &mut at, 1..=n, 1.0, 52.0, |d| d);
            r.accessible_name(tr("Seite"));
            p.at = at.clamp(1, n) - 1;
            ui.label(RichText::new(crate::i18n::trf("von {}", &[&n])).size(13.0).color(k.text));
            if small(ui, k, Icon::Next, "", "Nächste Seite", false, gate(p.at + 1 < n, "Das ist die letzte Seite")).clicked() {
                p.at += 1;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if small(ui, k, Icon::Fit, "", "An das Fenster anpassen", p.zoom.is_none(), true).clicked() {
                p.zoom = None;
            }
            let wide = (room.x - AIR) / page.x;
            if room.x > 330.0 && small(ui, k, Icon::TopicSize, "", "Seitenbreite im Fenster", p.zoom.is_some_and(|z| (z - wide).abs() < 1e-3), true).clicked() {
                p.zoom = Some(wide);
            }
            let now = z / full;
            if small(ui, k, Icon::ZoomIn, "", "Vergrößern", false, gate(now < *ZOOM.end(), "Größer geht es nicht")).clicked() {
                p.zoom_to(now * 1.25, full);
            }
            ui.add_sized([44.0, 20.0], egui::Label::new(RichText::new(format!("{:.0} %", now * 100.0)).size(13.0).color(k.text)));
            if small(ui, k, Icon::ZoomOut, "", "Verkleinern", false, gate(now > *ZOOM.start(), "Kleiner geht es nicht")).clicked() {
                p.zoom_to(now / 1.25, full);
            }
        });
    });
}
