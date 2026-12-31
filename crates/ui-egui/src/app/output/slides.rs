//! Folien der Präsentation auf Papier: je Folie ein Stück, gezeichnet wie in der Präsentation.

use super::views::Captured;
use super::*;

/// Schriftgröße eines eigenen Folientitels und sein Abstand zur Map
const TITLE: f32 = 26.0;
const TITLE_GAP: f32 = 24.0;
/// Rand um den Inhalt einer Folie und ihre kleinste Breite
const SLIDE_PAD: f32 = 32.0;
const SLIDE_MIN: f32 = 640.0;

/// Folie im Format 16:9 um den Inhalt, damit der Hintergrund des Designs Platz hat.
fn frame(content: Rect) -> Rect {
    let c = content.expand(SLIDE_PAD);
    let w = c.width().max(c.height() * 16.0 / 9.0).max(SLIDE_MIN);
    Rect::from_center_size(c.center(), vec2(w, w * 9.0 / 16.0))
}

impl Mindfrei {
    pub(super) fn slide_captures(&mut self) -> Vec<Captured> {
        let list = mindfrei_core::slides::shown(&self.s.map);
        let own = !mindfrei_core::slides::slides(&self.s.map).is_empty();
        let painter = egui::Painter::new(self.ctx.clone().unwrap_or_default(), egui::LayerId::background(), Rect::EVERYTHING);
        let theme = self.view_theme();
        let mut out = Vec::new();
        for (i, slide) in list.iter().enumerate() {
            // die automatische Übersicht zeigt die Map, wie sie ist
            let folds = if i > 0 || own { self.unfold_slide(slide.node, slide.levels) } else { Vec::new() };
            let view = self.view_root.replace(slide.node);
            self.sizes.get_mut().clear();
            let lines = self.compute_lines(&painter);
            let layout = self.make_layout(&painter, &lines, slide.node);
            let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
            let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
            let none = std::collections::HashSet::new();
            let mut scene = draw::Scene {
                map: &self.s.map,
                layout: &layout,
                theme: &theme,
                lines: &lines_fn,
                text_w: &tw,
                z: 1.0,
                origin: Pos2::ZERO,
                selected: None,
                multi: &none,
                images: &self.images,
                clip: None,
                hits: &none,
                sel_arrow: None,
                hover: None,
                ui: false,
                show: Default::default(),
            };
            let e = scene.extent();
            let b = layout.bounds;
            let mut area = if e.is_positive() { e } else { Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h)) };
            // eigener Titel, wenn er vom Text des Themas abweicht
            let text = self.s.map.nodes[slide.node].text.split_whitespace().collect::<Vec<_>>().join(" ");
            let title = Some(slide.title.trim()).filter(|t| own && *t != text);
            let at = pos2(area.center().x, area.top() - TITLE_GAP);
            if let Some(t) = title {
                area = area.union(Rect::from_center_size(at - vec2(0.0, TITLE / 2.0), vec2(tw(t, TITLE, true) + 8.0, TITLE * 1.3)));
            }
            area = frame(area);
            // die Folie beginnt bei (0, 0), denn dort setzt der Hintergrund des Designs an
            let shift = -area.min.to_vec2();
            area = area.translate(shift);
            scene.origin = Pos2::ZERO + shift;
            scene.show.slide = Some(area);
            let mut pen = draw::SvgPen { out: String::new(), images: &self.images, size: Some(area.size().into()) };
            scene.draw(&mut pen);
            let mut svg = pen.out;
            if let Some(t) = title {
                let at = at + shift;
                svg.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{TITLE}\" font-weight=\"600\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n",
                    at.x,
                    at.y,
                    draw::svg_family(crate::fonts::DEFAULT),
                    draw::rgba(theme.text),
                    draw::esc(t)
                ));
            }
            out.push(Captured::slide(area, svg));
            self.view_root = view;
            for (n, f) in folds {
                self.s.map.nodes[n].folded = f;
            }
        }
        out
    }
}
