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

/// Zwei Finger auf dem Trackpad, während der Zeiger neben der Ansicht `area` steht, etwa noch auf
/// „Speichern“: Sie zoomen die Ansicht um ihre Mitte. Über Menüs und Fenstern nicht, und das Mausrad gilt
/// immer nur der Stelle unter dem Zeiger.
pub(super) fn pinch_beside(ctx: &egui::Context, area: Rect) -> Option<Pos2> {
    let pinch = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Zoom(_))));
    if !pinch || notch::zoomed(ctx, 1.0).is_some() {
        return None;
    }
    // ohne bekannten Zeiger gilt die Geste der Ansicht
    let free = ctx.input(|i| i.pointer.hover_pos()).is_none_or(|at| {
        !area.contains(at) && dialog::layer_at(ctx, at).is_none_or(|l| l.order == egui::Order::Background)
    });
    (free && ctx.memory(|m| m.top_modal_layer().is_none())).then(|| area.center())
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

    /// Die Map passt nicht lesbar ins Fenster, und ihre Anordnung ist neu: Der ausgewählte Punkt bleibt wie
    /// die Schreibmarke in Word, wo er war, oder kommt ins Bild. `false`: Er ist nicht zu sehen.
    pub(super) fn keep_place(&mut self, area: Rect, layout: &Layout) -> bool {
        let Some(now) = (!self.no_topic()).then(|| layout.get(self.s.sel)).flatten() else { return false };
        let spot = |p: &mindfrei_core::layout::Placed| {
            let (x, y) = p.rect.center();
            vec2(x, y)
        };
        let was = self.last_layout.as_ref().and_then(|l| l.get(self.s.sel)).map(|p| spot(p) * self.zoom + self.pan);
        let seen = was.filter(|&at| area.shrink(60.0).contains(area.center() + at));
        // so klein ist nichts zu lesen
        if self.zoom < 0.35 {
            self.zoom = 0.75;
        }
        self.pan = seen.unwrap_or_default() - spot(now) * self.zoom;
        true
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

    /// Nächste runde Stufe in Zehnerschritten wie mit + und − in der Statusleiste von Word. Unter 20 %
    /// wären zehn Prozent ein Sprung auf das Doppelte; dort wächst jede Stufe um ein Fünftel.
    pub(super) fn step_view_zoom(&mut self, up: bool) {
        let Some(z) = self.view_zoom() else { return };
        let tens = (z * 100.0).round() / 10.0;
        self.glide.want();
        self.gantt_view.glide = true;
        self.set_view_zoom(match up {
            true if z < 0.195 => (z * 1.2).min(0.2),
            false if z < 0.205 => z / 1.2,
            true => (tens.floor() + 1.0) / 10.0,
            false => (tens.ceil() - 1.0) / 10.0,
        });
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
        assert!((a.zoom - 1.2).abs() < 0.001, "{}", a.zoom);
        // Menüband, Tasten und Statusleiste gehen dieselben Stufen; ganz klein ohne Sprung
        for (from, up, to) in [(0.87, "view.zoomIn", 0.9), (0.87, "view.zoomOut", 0.8), (0.3, "view.zoomOut", 0.2), (0.19, "view.zoomIn", 0.2), (0.15, "view.zoomIn", 0.18), (0.2, "view.zoomOut", 0.2 / 1.2)] {
            a.zoom = from;
            a.run(up);
            assert!((a.zoom - to).abs() < 0.001, "{up} von {from}: {}", a.zoom);
        }
        a.zoom = 1.2;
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
        assert!((a.view_zoom().unwrap() - 1.2).abs() < 0.001);
    }

    #[test]
    fn a_pinch_works_wherever_the_pointer_rests() {
        use egui::Event;
        let mut p = surfaces::start(|_| {});
        p.frames(vec![], 4);
        let area = p.app.canvas_rect.unwrap();
        // auf der Symbolleiste, dem Menüband und der Fußzeile, etwa nach einem Klick auf „Speichern“
        for at in [pos2(300.0, 18.0), pos2(400.0, 130.0), pos2(area.center().x, area.bottom() + 12.0), area.center()] {
            p.app.zoom = 1.0;
            p.frames(vec![Event::PointerMoved(at)], 2);
            let middle = p.app.pan;
            p.frames(vec![Event::Zoom(1.2)], 2);
            assert!((p.app.zoom - 1.2).abs() < 0.001, "{at:?}: {}", p.app.zoom);
            // was in der Mitte zu sehen ist, bleibt dort
            assert!((p.app.pan - middle * 1.2).length() < 0.5, "{at:?}");
        }
        // Zeiger unbekannt, etwa gleich nach dem Start
        p.app.zoom = 1.0;
        p.frames(vec![Event::PointerGone], 2);
        p.frames(vec![Event::Zoom(1.2)], 2);
        assert!((p.app.zoom - 1.2).abs() < 0.001, "ohne Zeiger: {}", p.app.zoom);
        // Mausrad mit Strg über dem Menüband: wie bisher nichts
        p.frames(vec![Event::PointerMoved(pos2(400.0, 130.0))], 2);
        let modifiers = Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, ..Modifiers::NONE };
        p.frames(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, 1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers }], 12);
        assert!((p.app.zoom - 1.2).abs() < 0.001, "{}", p.app.zoom);
        // ein Fenster davor hält die Ansicht an
        p.app.run("dialog.font");
        p.frames(vec![Event::PointerMoved(pos2(400.0, 130.0))], 4);
        p.frames(vec![Event::Zoom(1.2)], 2);
        assert!((p.app.zoom - 1.2).abs() < 0.001, "{}", p.app.zoom);
        p.app.details = None;
        // ebenso die Zeitskala
        p.app.run("view.gantt");
        p.frames(vec![], 4);
        p.app.run("view.zoom100");
        p.frames(vec![Event::PointerMoved(pos2(300.0, 18.0))], 3);
        p.frames(vec![Event::Zoom(1.2)], 2);
        assert!((p.app.gantt.day_w - 1.2 * DAY).abs() < 0.01, "{}", p.app.gantt.day_w);
    }

    /// Datei frisch geöffnet, gespeichert, dann zwei Finger
    #[test]
    fn a_pinch_works_after_opening_and_saving() {
        use egui::Event;
        let d = std::env::temp_dir().join(format!("mindfrei-zoom-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("Plan.mm");
        std::fs::write(&file, crate::mm::write(&Map::new("Plan"))).unwrap();
        let mut p = surfaces::start(|_| {});
        for save in [false, true] {
            p.app.load(file.clone());
            p.frames(vec![], 3);
            if save {
                p.app.s.dirty = true;
                assert!(p.app.save(false));
            }
            p.frames(vec![], 3);
            let at = p.app.canvas_rect.unwrap().center() + vec2(150.0, 90.0);
            let before = p.app.zoom;
            p.frames(vec![Event::PointerMoved(at), Event::Zoom(1.2)], 6);
            assert!((p.app.zoom / before - 1.2).abs() < 0.001, "{save}: {before} {}", p.app.zoom);
        }
        std::fs::remove_dir_all(&d).ok();
    }
}
