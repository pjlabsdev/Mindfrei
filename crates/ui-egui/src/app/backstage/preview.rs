//! Seitenansicht auf den Seiten Exportieren und Drucken: genau das, was in die Datei bzw. aufs
//! Papier kommt. Gezeichnet wird im Hintergrund, damit die Auswahl flüssig bleibt.

use super::*;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Receiver};

#[derive(Default)]
pub struct Preview {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Inner,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Inner {
    /// wovon die Seiten abhängen; ändert es sich, wird neu gezeichnet
    key: Option<(u64, bool)>,
    /// SVG je Blatt bzw. Bild
    pages: Vec<String>,
    error: Option<String>,
    at: usize,
    /// Bildpunkte, für die gezeichnet wurde; bei anderer Fenstergröße neu, damit Schrift scharf bleibt
    pixels: (u32, u32),
    shown: Option<(usize, egui::TextureHandle)>,
    job: Option<(usize, Receiver<Option<egui::ColorImage>>)>,
}

/// Prüfsumme von allem, was sich bei offener Seite ändern kann.
#[cfg(not(target_arch = "wasm32"))]
fn key_of(app: &Mindfrei, sel: &crate::export::Selection) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    sel.hash(&mut h);
    // solange die Seite offen ist, ändert sich an der Map nur die Seiteneinrichtung
    let m = &app.s.map;
    (&m.style.page, m.page_index, app.s.undo.len(), app.theme).hash(&mut h);
    app.canvas_dark().hash(&mut h);
    h.finish()
}

/// Ein SVG über mehrere Blätter in eines je Blatt teilen (nur der sichtbare Ausschnitt wechselt).
#[cfg(not(target_arch = "wasm32"))]
fn split(svg: String, sheets: Option<crate::page::Sheets>) -> Vec<String> {
    let Some(sh) = sheets.filter(|s| s.count() > 1) else { return vec![svg] };
    let Some(end) = svg.find('>') else { return vec![svg] };
    let (pw, ph) = sh.page;
    let mut out = Vec::new();
    for r in 0..sh.rows {
        for c in 0..sh.cols {
            out.push(format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw:.2}\" height=\"{ph:.2}\" viewBox=\"{:.2} {:.2} {pw:.2} {ph:.2}\"><svg width=\"{:.2}\" height=\"{:.2}\"{}",
                c as f32 * pw,
                r as f32 * ph,
                sh.cols as f32 * pw,
                sh.rows as f32 * ph,
                format_args!("{}</svg>", &svg[end..])
            ));
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn raster(svg: &str, room: (u32, u32)) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_str(svg, &svg_options()).ok()?;
    let size = tree.size();
    let z = (room.0 as f32 / size.width().max(1.0)).min(room.1 as f32 / size.height().max(1.0));
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() * z).ceil().max(1.0) as u32, (size.height() * z).ceil().max(1.0) as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(z, z), &mut pm.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data()))
}

/// Vorschau in `size` mit Blättern wie in Office. `paged`: Blätter (PDF, Druck), sonst das Bild.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn preview(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, size: Vec2, paged: bool) {
    let sel = app.export_selection();
    let key = sel.as_ref().ok().map(|s| (key_of(app, s), paged));
    if key.is_none() || app.export_preview.inner.key != key {
        let (pages, error) = match sel.and_then(|s| app.drawn(&s, paged)) {
            Ok(v) => (v.into_iter().flat_map(|(s, sh)| split(s, sh)).collect(), None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let p = &mut app.export_preview.inner;
        // das alte Bild bleibt stehen, bis das neue fertig ist
        let shown = p.shown.take().map(|(_, t)| (usize::MAX, t));
        *p = Inner { key, at: p.at.min(Vec::len(&pages).saturating_sub(1)), shown: shown.filter(|_| error.is_none()), error, pages, pixels: p.pixels, job: None };
    }
    let p = &mut app.export_preview.inner;
    let n = p.pages.len();
    // mehrere Blätter: darunter bleibt Platz zum Blättern
    let size = if n > 1 { size - vec2(0.0, 32.0) } else { size };
    let ppp = ui.ctx().pixels_per_point();
    let pixels = (((size.x - 24.0) * ppp).max(50.0) as u32, ((size.y - 24.0) * ppp).max(50.0) as u32);
    if p.pixels != pixels {
        p.pixels = pixels;
        p.job = None;
        if let Some(s) = &mut p.shown {
            s.0 = usize::MAX;
        }
    }
    if let Some((i, rx)) = &p.job {
        match rx.try_recv() {
            Ok(img) => {
                let i = *i;
                p.shown = img.map(|img| (i, ui.ctx().load_texture("export_preview", img, egui::TextureOptions::LINEAR)));
                p.job = None;
                if p.shown.is_none() {
                    p.error = Some(crate::i18n::tr("Die Vorschau lässt sich nicht zeichnen").into());
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => p.job = None,
        }
    }
    if n > 0 && p.error.is_none() && p.job.as_ref().map(|j| j.0) != Some(p.at) && p.shown.as_ref().map(|s| s.0) != Some(p.at) {
        let (tx, rx) = channel();
        let (svg, ctx) = (p.pages[p.at].clone(), ui.ctx().clone());
        let _work = std::thread::spawn(move || {
            let _ = tx.send(raster(&svg, pixels));
            ctx.request_repaint();
        });
        // Bilder und Klicktests sollen nicht vom Tempo des Rechners abhängen
        #[cfg(test)]
        let _ = _work.join();
        p.job = Some((p.at, rx));
    }
    ui.vertical(|ui| {
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(area, 4.0, k.window);
        if let Some(e) = &p.error {
            let g = painter.layout(crate::i18n::tr_dyn(e), FontId::proportional(14.0), k.dim, area.width() - 40.0);
            painter.galley(area.center() - g.size() / 2.0, g, k.dim);
        } else if let Some((_, tex)) = &p.shown {
            let s = tex.resolution_vec2();
            let z = ((area.width() - 24.0) / s.x).min((area.height() - 24.0) / s.y);
            let r = Rect::from_center_size(area.center(), s * z);
            painter.rect_filled(r.translate(vec2(2.0, 3.0)), 0.0, Color32::from_black_alpha(45));
            painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
        } else if p.job.is_some() {
            // die erste Vorschau liest die Schriften des Systems, das kann eine Sekunde dauern
            let at = Rect::from_center_size(area.center(), vec2(28.0, 28.0));
            crate::app::syslook::spinner(&mut ui.new_child(egui::UiBuilder::new().max_rect(at)), 28.0);
        }
        if n > 1 {
            // wie in Word mittig unter dem Blatt: ‹ 1 von 3 ›
            ui.spacing_mut().item_spacing.y = 4.0;
            let text = crate::i18n::trf("{} von {}", &[&(p.at + 1), &n]);
            let text = ui.painter().layout_no_wrap(text, FontId::proportional(13.0), k.text);
            ui.horizontal(|ui| {
                ui.add_space(((size.x - text.size().x - 2.0 * 26.0 - 16.0) / 2.0).max(0.0));
                ui.spacing_mut().item_spacing.x = 8.0;
                if crate::app::ribbon::small(ui, k, Icon::Previous, "", "Vorige Seite", false, p.at > 0).clicked() {
                    p.at -= 1;
                }
                ui.label(text);
                if crate::app::ribbon::small(ui, k, Icon::Next, "", "Nächste Seite", false, p.at + 1 < n).clicked() {
                    p.at += 1;
                }
            });
        }
    });
}
