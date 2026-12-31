//! Scrollbalken der Arbeitsfläche (rechts senkrecht, unten waagrecht) wie in Word.
//!
//! Der Bereich, durch den gescrollt wird, ist das Blatt (bzw. die Map) mit etwas Rand,
//! vereinigt mit dem gerade sichtbaren Ausschnitt. Beim Ziehen bleibt dieser Bereich fest,
//! damit der Schieber nicht unter dem Zeiger wegläuft.

use super::*;

/// Dicke der Leiste in Pixeln.
pub(in crate::app) const BAR: f32 = 12.0;
/// Rand um Blatt bzw. Map, bis zu dem man scrollen kann (Bildschirm-Pixel).
const MARGIN: f32 = 60.0;
/// Kleinste Länge des Schiebers.
const MIN_THUMB: f32 = 28.0;

/// Eine Achse: Anfang und Länge des Bereichs, sichtbarer Anfang und sichtbare Länge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Axis {
    pub lo: f32,
    pub len: f32,
    pub view_lo: f32,
    pub view_len: f32,
    /// Blatt bzw. Map liegen ohne Rand ganz im sichtbaren Ausschnitt.
    pub fits: bool,
}

impl Axis {
    /// Muss gescrollt werden können?
    pub fn needed(&self) -> bool {
        !self.fits && self.len > self.view_len + 1.0
    }
    /// Lage und Länge des Schiebers auf einer Leiste der Länge `track`.
    pub fn thumb(&self, track: f32) -> (f32, f32) {
        let len = (track * self.view_len / self.len.max(1.0)).clamp(MIN_THUMB.min(track), track);
        let free = (self.len - self.view_len).max(1.0);
        let at = ((self.view_lo - self.lo) / free).clamp(0.0, 1.0) * (track - len);
        (at, len)
    }
    /// Wie viele Bildschirm-Pixel Inhalt einem Pixel Schieberweg entsprechen.
    pub fn ratio(&self, track: f32) -> f32 {
        let (_, len) = self.thumb(track);
        let free_track = (track - len).max(1.0);
        (self.len - self.view_len).max(0.0) / free_track
    }
}

/// Bereich in Bildschirmkoordinaten aus dem Weltrechteck `content`.
pub(in crate::app) fn axes(content: Rect, area: Rect, origin: Pos2, z: f32) -> (Axis, Axis) {
    let raw = Rect::from_min_max(origin + content.min.to_vec2() * z, origin + content.max.to_vec2() * z);
    let e = raw.expand(MARGIN).union(area);
    let fits_x = raw.left() >= area.left() - 0.5 && raw.right() <= area.right() + 0.5;
    let fits_y = raw.top() >= area.top() - 0.5 && raw.bottom() <= area.bottom() + 0.5;
    (
        Axis { lo: e.left(), len: e.width(), view_lo: area.left(), view_len: area.width(), fits: fits_x },
        Axis { lo: e.top(), len: e.height(), view_lo: area.top(), view_len: area.height(), fits: fits_y },
    )
}

/// Gemerkter Bereich (Welt) während des Ziehens.
#[derive(Clone, Copy)]
struct Frozen(Rect, bool);

impl Mindfrei {
    /// Zeichnet die Scrollbalken und verschiebt die Ansicht beim Ziehen, Klicken oder Mausrad.
    /// `content` ist das Blatt oder die Map in Weltkoordinaten.
    pub(in crate::app) fn scrollbars(&mut self, ui: &mut egui::Ui, area: Rect, content: Rect) {
        let id_h = egui::Id::unique("pj_scroll_h");
        let id_v = egui::Id::unique("pj_scroll_v");
        let frozen: Option<Frozen> = ui.ctx().data(|d| d.get_temp(egui::Id::unique("pj_scroll_frozen")));
        let content = frozen.map_or(content, |f| f.0);
        let mut grab = frozen.map(|f| f.1);
        let origin = area.center() + self.pan;
        let (ax, ay) = axes(content, area, origin, self.zoom);
        let dragging = frozen.is_some();
        let show_h = ax.needed() || dragging;
        let show_v = ay.needed() || dragging;
        let k = ribbon::Tok::palette(self.ui_dark());
        let painter = ui.painter_at(area);
        let corner = if show_h && show_v { BAR } else { 0.0 };
        let mut any_drag = false;
        let mut bar = |horizontal: bool, axis: Axis, this: &mut Self| {
            let track = if horizontal {
                Rect::from_min_max(pos2(area.left(), area.bottom() - BAR), pos2(area.right() - corner, area.bottom()))
            } else {
                Rect::from_min_max(pos2(area.right() - BAR, area.top()), pos2(area.right(), area.bottom() - corner))
            };
            let tl = if horizontal { track.width() } else { track.height() };
            let resp = ui.interact(track, if horizontal { id_h } else { id_v }, Sense::CLICK | Sense::DRAG);
            let (at, len) = axis.thumb(tl);
            let thumb = if horizontal {
                Rect::from_min_size(pos2(track.left() + at, track.top()), vec2(len, BAR))
            } else {
                Rect::from_min_size(pos2(track.left(), track.top() + at), vec2(BAR, len))
            };
            let along = |p: Pos2| if horizontal { p.x } else { p.y };
            let ratio = axis.ratio(tl);
            let mut shift = 0.0;
            if resp.dragged() {
                any_drag = true;
                let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(thumb.center());
                // Klick in die Leiste neben dem Schieber blättert nur, Ziehen am Schieber verschiebt
                let on_thumb = *grab.get_or_insert_with(|| thumb.expand(2.0).contains(start));
                if on_thumb {
                    let d = resp.drag_delta();
                    shift = (if horizontal { d.x } else { d.y }) * ratio;
                }
            } else if resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let page = axis.view_len * 0.9;
                    let t0 = along(thumb.min);
                    if along(p) < t0 {
                        shift = -page;
                    } else if along(p) > t0 + len {
                        shift = page;
                    }
                }
            }
            if resp.hovered() {
                let s = ui.input(|i| i.smooth_scroll_delta);
                // Mausrad über der waagrechten Leiste scrollt quer
                let w = if horizontal { if s.x != 0.0 { s.x } else { s.y } } else { s.y };
                shift -= w;
            }
            // Begrenzen: nicht über den Bereich hinaus
            let lo = axis.lo - axis.view_lo;
            let hi = axis.lo + axis.len - (axis.view_lo + axis.view_len);
            let shift = shift.clamp(lo.min(0.0), hi.max(0.0));
            if shift != 0.0 {
                ui.ctx().request_repaint();
                if horizontal {
                    this.pan.x -= shift;
                } else {
                    this.pan.y -= shift;
                }
            }
            let hot = resp.hovered() || resp.dragged();
            painter.rect_filled(track, 0.0, k.window.gamma_multiply(if hot { 0.95 } else { 0.8 }));
            let line = if horizontal { [track.left_top(), track.right_top()] } else { [track.left_top(), track.left_bottom()] };
            painter.line_segment(line, Stroke::new(1.0, k.border));
            let col = if resp.dragged() { k.dim } else if hot { k.dim.gamma_multiply(0.8) } else { k.disabled };
            painter.rect_filled(thumb.shrink(2.5), CornerRadius::same(4), col);
        };
        if show_h {
            bar(true, ax, self);
        }
        if show_v {
            bar(false, ay, self);
        }
        if corner > 0.0 {
            painter.rect_filled(Rect::from_min_max(area.right_bottom() - vec2(BAR, BAR), area.right_bottom()), 0.0, k.window.gamma_multiply(0.8));
        }
        ui.ctx().data_mut(|d| {
            let key = egui::Id::unique("pj_scroll_frozen");
            if any_drag {
                if frozen.is_none() {
                    d.insert_temp(key, Frozen(content, grab.unwrap_or(false)));
                }
            } else {
                d.remove::<Frozen>(key);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_needs_no_bar() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let (ax, ay) = axes(Rect::from_center_size(Pos2::ZERO, vec2(200.0, 100.0)), area, area.center(), 1.0);
        assert!(!ax.needed() && !ay.needed());
    }

    #[test]
    fn zoomed_in_needs_bars_and_thumb_is_smaller() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let (ax, ay) = axes(Rect::from_center_size(Pos2::ZERO, vec2(600.0, 400.0)), area, area.center(), 3.0);
        assert!(ax.needed() && ay.needed());
        let (at, len) = ax.thumb(800.0);
        assert!(len < 800.0 * 0.5);
        // mittig: Schieber in der Mitte
        assert!(((at + len / 2.0) - 400.0).abs() < 1.0);
        // ein Pixel Schieberweg bewegt mehr als ein Pixel Inhalt
        assert!(ax.ratio(800.0) > 1.0);
    }

    #[test]
    fn scrolled_to_edge_puts_thumb_at_end() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let content = Rect::from_center_size(Pos2::ZERO, vec2(600.0, 400.0));
        let z = 3.0;
        // rechter Rand des Inhalts (+ Rand) genau am rechten Rand der Ansicht
        let origin = pos2(800.0 - MARGIN - 300.0 * z, 300.0);
        let (ax, _) = axes(content, area, origin, z);
        let (at, len) = ax.thumb(800.0);
        assert!((at + len - 800.0).abs() < 0.5);
    }
}
