//! Wegpunkte der ausgewählten Beziehung: setzen, entfernen und der Hinweis, wenn eine von Hand
//! geführte Linie durch ein Thema läuft.

use super::*;
use mindfrei_core::look::{ArrowLook, Via};
use mindfrei_core::route;
use serde_json::json;

impl Mindfrei {
    /// Linienzug der Beziehung `i` in Weltkoordinaten.
    fn world_line(&self, i: usize) -> Vec<Pos2> {
        let path = self.last_layout.as_ref().and_then(|l| route::arrow_path(l, i));
        path.map(|p| p.iter().flat_map(|c| draw::bezier_points(c.map(|(x, y)| egui::pos2(x, y)), 24)).collect()).unwrap_or_default()
    }

    /// Mitte der Linie von Beziehung `i` in Weltkoordinaten.
    pub(super) fn line_middle(&self, i: usize) -> Option<Pos2> {
        Some(self.world_line(i)).filter(|l| l.len() > 1).map(|l| draw::polyline_at(&l, 0.5))
    }

    /// Wegpunkte der Beziehung `i` in Weltkoordinaten.
    pub(super) fn waypoints(&self, i: usize) -> Vec<(f32, f32)> {
        let Some(origin) = self.last_layout.as_ref().and_then(|l| route::via_origin(l, &self.s.map, i)) else { return Vec::new() };
        let Some(a) = self.s.map.arrows.get(i) else { return Vec::new() };
        ArrowLook::of(a).via.points().iter().map(|p| (origin.0 + p.0, origin.1 + p.1)).collect()
    }

    /// Nummer des Wegpunkts, der höchstens `near` von `at` entfernt liegt.
    pub(super) fn waypoint_near(&self, i: usize, at: (f32, f32), near: f32) -> Option<usize> {
        self.waypoints(i).iter().position(|p| (p.0 - at.0).hypot(p.1 - at.1) <= near)
    }

    /// Neuer Wegpunkt an der Stelle `at`, sonst in der Mitte der Linie.
    pub(super) fn add_waypoint(&mut self, i: usize, at: Option<(f32, f32)>) {
        let line = self.world_line(i);
        let Some(origin) = self.last_layout.as_ref().and_then(|l| route::via_origin(l, &self.s.map, i)) else { return };
        if line.len() < 2 {
            return;
        }
        let new = at.map_or_else(|| draw::polyline_at(&line, 0.5), |p| egui::pos2(p.0, p.1));
        let mut points = self.waypoints(i);
        if points.len() >= Via::MAX {
            self.refuse(Some("Wegpunkt hinzufügen"), "Mehr als acht Wegpunkte gehen nicht");
            return;
        }
        // in der Reihenfolge entlang der Linie einsortieren
        let along = |p: (f32, f32)| draw::polyline_fraction(&line, egui::pos2(p.0, p.1));
        let here = along((new.x, new.y));
        let k = points.iter().position(|&p| along(p) > here).unwrap_or(points.len());
        points.insert(k, (new.x, new.y));
        self.set_waypoints(i, &points, origin);
    }

    pub(super) fn remove_waypoint(&mut self, i: usize, k: usize) {
        let Some(origin) = self.last_layout.as_ref().and_then(|l| route::via_origin(l, &self.s.map, i)) else { return };
        let mut points = self.waypoints(i);
        if k < points.len() {
            points.remove(k);
            self.set_waypoints(i, &points, origin);
        }
    }

    fn set_waypoints(&mut self, i: usize, points: &[(f32, f32)], origin: (f32, f32)) {
        let via: Vec<[f32; 2]> = points.iter().map(|p| [p.0 - origin.0, p.1 - origin.1]).collect();
        self.exec("arrow.style", json!({"index": i, "via": via}));
    }

    /// Läuft die von Hand geführte Beziehung `i` durch ein anderes Thema?
    pub(super) fn line_through_topic(&self, i: usize) -> bool {
        let (Some(a), Some(l)) = (self.s.map.arrows.get(i), self.last_layout.as_ref()) else { return false };
        if a.bend.is_none() && ArrowLook::of(a).via.is_empty() {
            return false;
        }
        let Some((from, to)) = route::arrow_ends(l, &self.s.map, a) else { return false };
        let line = self.world_line(i);
        let inside = |p: &Pos2, r: &mindfrei_core::layout::Rect| r.contains(p.x, p.y);
        // dicht abgetastet: die Stücke gerader Strecken sind lang
        let dense = line.windows(2).flat_map(|w| {
            let n = (w[0].distance(w[1]) / 4.0).ceil().max(1.0) as usize;
            (0..n).map(move |k| w[0] + (w[1] - w[0]) * (k as f32 / n as f32))
        });
        dense.into_iter().any(|p| l.placed.iter().any(|n| n.id != from && n.id != to && inside(&p, &n.rect)))
    }
}
