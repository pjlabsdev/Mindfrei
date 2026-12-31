//! Vorschaubilder der Folienleiste: jede Folie klein so gezeichnet, wie die Präsentation sie zeigt.

use super::*;
use crate::app::measure::Lines;
use std::collections::HashMap;
use std::rc::Rc;

/// Mehr Punkte zeichnet kein Vorschaubild; darüber steht nur der Titel auf dem Blatt.
const MOST: usize = 400;

/// Angeordnete Folien; gilt, solange sich die Map nicht geändert hat.
#[derive(Default)]
pub(super) struct Thumbs {
    key: Option<Key>,
    made: HashMap<(NodeId, Option<u32>), Arranged>,
}

/// Verlauf, Zahl der Punkte (ein abgebrochenes Anlegen verkürzt die Map ohne neuen Schritt), Dokument,
/// Seite, Bildschirmskala und geladene Bilder
type Key = ((u64, u64), (usize, usize), u64, usize, u32, usize);

/// Zeilen und Anordnung einer Folie
type Arranged = (Rc<Lines>, Rc<Layout>);

impl Mindfrei {
    /// Folie `sl` in `r` zeichnen (Seitenverhältnis 16:9, Rand wie in der Präsentation).
    pub(super) fn slide_thumb(&mut self, painter: &egui::Painter, r: Rect, sl: &slides::Shown) {
        let t = self.view_theme();
        painter.rect_filled(r, 2.0, t.background);
        let key = (self.s.revision(), (self.s.map.nodes.len(), self.s.map.count()), self.document as u64, self.s.map.page_index, painter.ctx().pixels_per_point().to_bits(), self.images.entries.borrow().len());
        // während des Tippens oder Ziehens bleibt das Bild stehen
        if self.slides.thumbs.key != Some(key) {
            self.slides.thumbs = Thumbs { key: Some(key), made: HashMap::new() };
        }
        // wie in der Präsentation: ausgeklappt bis zur Tiefe der Folie
        let view = self.view_root.replace(sl.node);
        let folds = self.unfold_slide(sl.node, sl.levels);
        let at = (sl.node, sl.levels);
        let (lines, layout) = match self.slides.thumbs.made.get(&at) {
            Some(m) => m.clone(),
            None => {
                let lines = self.compute_lines(painter);
                let was = route::set_quick(true);
                let layout = self.make_layout(painter, &lines, sl.node);
                route::set_quick(was);
                let made = (Rc::new(lines), Rc::new(layout));
                self.slides.thumbs.made.insert(at, made.clone());
                made
            }
        };
        if layout.placed.len() <= MOST {
            let b = layout.bounds;
            let room = r.shrink(8.0);
            let z = (room.width() / b.w.max(1.0)).min(room.height() / b.h.max(1.0)).min(0.6);
            let origin = r.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * z;
            let painter = painter.with_clip_rect(painter.clip_rect().intersect(r));
            let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
            let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
            let none = std::collections::HashSet::new();
            draw::Scene {
                map: &self.s.map,
                layout: &layout,
                theme: &t,
                lines: &lines_fn,
                text_w: &tw,
                z,
                origin,
                selected: None,
                multi: &none,
                images: &self.images,
                clip: None,
                hits: &none,
                sel_arrow: None,
                hover: None,
                ui: false,
                show: draw::Show { slide: Some(r), ..Default::default() },
            }
            .draw(&mut draw::EguiImagePen { painter: &painter, images: &self.images });
        } else {
            painter.text(r.center(), Align2::CENTER_CENTER, crate::i18n::trf("{} Punkte", &[&layout.placed.len()]), FontId::proportional(13.0), t.text);
        }
        for (n, f) in folds {
            self.s.map.nodes[n].folded = f;
        }
        self.view_root = view;
    }
}
