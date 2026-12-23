//! Zoom der gezeigten Ansicht: Die Map und die Zeitskala der Gantt-Ansicht haben je einen eigenen,
//! die übrigen Ansichten keinen. Statusleiste, Menüband und das Fenster „Zoom“ fragen hier nach.

use super::*;

/// 100 % der Zeitskala: ein Tag so breit wie auf der Stufe „Tage“
const DAY: f32 = 28.0;

/// Kleinster Zoom der Map, solange sie damit ganz ins Fenster passt
const MIN: f32 = 0.15;

/// Rand um die eingepasste Map auf jeder Seite (Bildschirm-Pixel)
const MARGIN: f32 = 40.0;

/// Zoom, bei dem `content` (Weltkoordinaten) mit Rand ganz in `area` passt.
pub(super) fn whole(content: Rect, area: Rect) -> f32 {
    let room = (area.size() - Vec2::splat(2.0 * MARGIN)).max(Vec2::splat(1.0));
    (room.x / content.width().max(1.0)).min(room.y / content.height().max(1.0)).max(0.001)
}

/// Befehle, die den Zoom ändern
pub(super) const ZOOM: [&str; 6] = ["view.fit", "view.zoom100", "view.zoomIn", "view.zoomOut", "view.selection", "dialog.zoom"];

impl Mindfrei {
    /// Zoom der gezeigten Ansicht (1 = 100 %); `None`, wenn sie keinen hat.
    pub(super) fn view_zoom(&self) -> Option<f32> {
        match self.view {
            View::Map => Some(self.zoom),
            View::Gantt => {
                // „Ganzer Plan“ steht als 0; dann zählt die Breite aus dem letzten Bild
                let w = if self.gantt.day_w > 0.0 { self.gantt.day_w } else { self.gantt_view.day_w };
                Some(if w > 0.0 { w / DAY } else { 1.0 })
            }
            View::Outline | View::Brainstorm | View::Kanban => None,
        }
    }

    /// Kleinster und größter Zoom der gezeigten Ansicht.
    pub(super) fn zoom_range(&self) -> std::ops::RangeInclusive<f32> {
        if self.view == View::Gantt {
            return views::DAY_W.start() / DAY..=views::DAY_W.end() / DAY;
        }
        // große Maps: so weit hinaus, dass alles ins Fenster passt
        MIN.min(self.whole_zoom).min(self.zoom)..=4.0
    }

    pub(super) fn set_view_zoom(&mut self, z: f32) {
        let r = self.zoom_range();
        let z = z.clamp(*r.start(), *r.end());
        match self.view {
            View::Map => self.zoom_to(z),
            View::Gantt => self.gantt.day_w = z * DAY,
            View::Outline | View::Brainstorm | View::Kanban => {}
        }
    }

    /// Nächste runde Stufe in Zehnerschritten wie mit + und − in der Statusleiste von Word.
    pub(super) fn step_view_zoom(&mut self, up: bool) {
        let Some(z) = self.view_zoom() else { return };
        let tens = (z * 100.0).round() / 10.0;
        self.glide.want();
        self.gantt_view.glide = true;
        self.set_view_zoom(if up { tens.floor() + 1.0 } else { tens.ceil() - 1.0 } / 10.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_view_has_its_own_zoom() {
        let mut a = headless::app(Map::new("Plan"));
        a.zoom = 1.0;
        a.run("view.zoomIn");
        a.step_view_zoom(true);
        assert!((a.zoom - 1.3).abs() < 0.001, "{}", a.zoom);
        // ohne eigenen Zoom bleibt der Zoom der Map, wie er war
        for v in ["view.outline", "view.kanban", "view.brainstorm"] {
            a.run(v);
            a.fit_next = false;
            for id in ["view.zoomIn", "view.zoomOut", "view.zoom100", "view.fit", "view.selection", "dialog.zoom"] {
                a.run(id);
            }
            a.step_view_zoom(true);
            a.set_view_zoom(2.0);
            assert!(a.view_zoom().is_none() && a.details.is_none() && !a.fit_next && a.center_on.is_none(), "{v}");
        }
        a.run("view.gantt");
        a.run("view.zoom100");
        assert_eq!((a.gantt.day_w, a.view_zoom()), (DAY, Some(1.0)));
        a.step_view_zoom(false);
        assert!((a.gantt.day_w - 0.9 * DAY).abs() < 0.001);
        a.set_view_zoom(100.0);
        assert_eq!(a.gantt.day_w, 60.0);
        a.run("view.map");
        assert!((a.view_zoom().unwrap() - 1.3).abs() < 0.001);
    }
}
