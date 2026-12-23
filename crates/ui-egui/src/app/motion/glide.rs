//! Ausschnitt der Map gleitet an seinen neuen Platz (Einpassen, Zoomstufen, Sprung zu einem Punkt).
//!
//! `zoom` und `pan` der App sind immer das Ziel; nur während ein Bild der Arbeitsfläche entsteht,
//! steht dort der Zwischenstand. Rollt oder zoomt jemand unterdessen selbst, gilt das sofort.

use super::*;
use crate::app::Mindfrei;
use egui::Vec2;

type Shot = (f32, Vec2);

#[derive(Default)]
pub struct Glide {
    /// zuletzt gezeigter Ausschnitt
    seen: Option<Shot>,
    /// laufende Bewegung: Anfang und Beginn
    run: Option<(Shot, f64)>,
    /// Ziel, solange der Zwischenstand in `zoom` und `pan` steht
    goal: Option<(Shot, Shot)>,
    /// das nächste Bild gleitet, statt zu springen
    wanted: bool,
}

impl Glide {
    /// Der nächste neue Ausschnitt wird angefahren.
    pub fn want(&mut self) {
        self.wanted = true;
    }

    /// Neue Map: nichts, von wo aus geglitten werden könnte.
    pub fn reset(&mut self) {
        *self = Glide::default();
    }
}

impl Mindfrei {
    /// Ziel steht in `zoom` und `pan`: gegen den Zwischenstand tauschen.
    pub(in crate::app) fn glide_begin(&mut self, ctx: &Context) {
        let goal = (self.zoom, self.pan);
        if std::mem::take(&mut self.glide.wanted) && on() {
            let now = ctx.input(|i| i.time);
            self.glide.run = self.glide.seen.filter(|s| (s.0 / goal.0).ln().abs() > 0.002 || (s.1 - goal.1).length() > 1.0).map(|s| (s, now));
        }
        self.glide.goal = None;
        let Some((from, start)) = self.glide.run else { return };
        let t = progress(ctx, start, LONG);
        if t >= 1.0 {
            self.glide.run = None;
            return;
        }
        // beide Werte gleichmäßig: jeder Punkt der Map läuft so geradeaus an sein Ziel
        let shown = (from.0 + (goal.0 - from.0) * t, from.1 + (goal.1 - from.1) * t);
        (self.zoom, self.pan) = shown;
        self.glide.goal = Some((goal, shown));
    }

    /// Bild fertig: wieder das Ziel einsetzen, außer der Ausschnitt wurde von Hand bewegt.
    pub(in crate::app) fn glide_end(&mut self) {
        self.glide.seen = Some((self.zoom, self.pan));
        if let Some((goal, shown)) = self.glide.goal.take() {
            if (self.zoom, self.pan) == shown {
                (self.zoom, self.pan) = goal;
            } else {
                self.glide.run = None;
            }
        }
    }

    /// Zoom um die Mitte des Fensters ändern: was dort zu sehen ist, bleibt dort.
    pub(in crate::app) fn zoom_to(&mut self, z: f32) {
        if self.zoom > 0.0 {
            self.pan *= z / self.zoom;
        }
        self.zoom = z;
    }
}
