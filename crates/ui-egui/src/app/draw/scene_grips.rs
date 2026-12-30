//! Griffe der ausgewählten Linie: Biegen, Umhängen, Beschriftung verschieben.

use super::*;
use mindfrei_core::look::{ArrowLook, LineShape};

impl Scene<'_> {
    /// Ziehpunkte zum Biegen: an der Linie des ausgewählten Punkts bzw. der ausgewählten Beziehung.
    pub fn handle_curve(&self) -> Option<(BendTarget, [Pos2; 4])> {
        if let Some(i) = self.sel_arrow {
            // am Oberthema eines eingeklappten Endes gibt es nichts zu biegen
            let a = self.map.arrows.get(i)?;
            // mit Wegpunkten biegt man an diesen
            if mindfrei_core::route::arrow_ends(self.layout, self.map, a) != Some((a.from, a.to)) || !ArrowLook::of(a).via.is_empty() {
                return None;
            }
            return self.arrow_curve(i).map(|c| (BendTarget::Arrow(i), c));
        }
        let id = self.selected?;
        if !self.multi.is_empty() {
            return None;
        }
        let p = self.layout.get(id)?;
        if !matches!(p.dir, Dir::Right | Dir::Left | Dir::Down | Dir::Up) || (self.layout.kind.brackets() && matches!(p.dir, Dir::Right | Dir::Left)) {
            return None;
        }
        let c = self.layout.curve(id)?;
        Some((BendTarget::Node(id), c.map(|(x, y)| self.s(x, y))))
    }

    /// Linienzug der ausgewählten Beziehung auf dem Bildschirm.
    pub fn sel_arrow_points(&self) -> Option<Vec<Pos2>> {
        let i = self.sel_arrow?;
        let path = self.arrow_path(i)?;
        Some(arrow_points(&path, &ArrowLook::of(self.map.arrows.get(i)?), self.z))
    }

    /// Griffe der ausgewählten Beziehung (Bildschirm): Anfang und Ende zum Umhängen, Beschriftung
    /// zum Verschieben entlang der Linie, bei gewinkelter Form das Mittelstück.
    pub fn arrow_parts(&self) -> Vec<(ArrowPart, Pos2)> {
        let (Some(i), Some(pts)) = (self.sel_arrow, self.sel_arrow_points()) else { return Vec::new() };
        let (Some(&first), Some(&end)) = (pts.first(), pts.last()) else { return Vec::new() };
        let lk = ArrowLook::of(&self.map.arrows[i]);
        let mut out = vec![(ArrowPart::From, first), (ArrowPart::To, end)];
        if let Some(r) = self.arrow_label(i, &pts) {
            out.push((ArrowPart::Label, r.center()));
        }
        let corners = self.arrow_path(i).map(|p| elbow_corners(&p)).unwrap_or_default();
        if !lk.via.is_empty() {
            let a = &self.map.arrows[i];
            if let Some(o) = mindfrei_core::route::via_origin(self.layout, self.map, i).filter(|_| mindfrei_core::route::arrow_ends(self.layout, self.map, a) == Some((a.from, a.to))) {
                out.extend(lk.via.points().iter().enumerate().map(|(k, p)| (ArrowPart::Via(k as u8), self.s(o.0 + p.0, o.1 + p.1))));
            }
        } else if lk.shape == LineShape::Elbow && elbow_offset(&corners).is_some() {
            let c = pos2(corners[1].x, (corners[1].y + corners[2].y) / 2.0);
            // liegt die Beschriftung darauf, steht der Griff darunter
            let below = self.arrow_label(i, &pts).filter(|r| !clear_of(*r, c)).map(|r| pos2(c.x, r.bottom() + 16.0));
            out.push((ArrowPart::Mid, below.unwrap_or(c)));
        }
        out
    }

    pub(super) fn bend_handles(&self, pen: &mut dyn Pen) {
        for (part, p) in self.arrow_parts() {
            let col = self.theme.select;
            match part {
                ArrowPart::From | ArrowPart::To => pen.rect(Rect::from_center_size(p, vec2(9.0, 9.0)), 1.5, self.theme.background, Some((1.8, col))),
                ArrowPart::Label => pen.circle(p + vec2(0.0, -14.0 * self.z), 3.5, col, None),
                ArrowPart::Via(_) => pen.circle(p, 5.0, self.theme.background, Some((1.8, col))),
                ArrowPart::Mid => pen.rect(Rect::from_center_size(p, vec2(7.0, 14.0)), 3.0, self.theme.background, Some((1.8, col))),
            }
        }
        let col = self.theme.select;
        if let Some((_, c)) = self.end_grips() {
            for (end, h) in [(c[0], c[1]), (c[3], c[2])] {
                pen.polyline(&[end, h], 1.0, col.gamma_multiply(0.6), true);
                pen.circle(h, 5.0, self.theme.background, Some((1.8, col)));
            }
        }
        if let Some(g) = self.middle_grip() {
            pen.circle(g.at, 5.5, col, Some((1.8, self.theme.background)));
        }
    }

    /// Form der ausgewählten Beziehung.
    fn sel_shape(&self) -> Option<LineShape> {
        self.map.arrows.get(self.sel_arrow?).map(|a| ArrowLook::of(a).shape)
    }

    /// Die beiden Ziehpunkte an den Enden; gerade und gewinkelte Beziehungen haben keine.
    pub fn end_grips(&self) -> Option<(BendTarget, [Pos2; 4])> {
        self.handle_curve().filter(|_| self.sel_shape().is_none_or(|s| s == LineShape::Curve))
    }

    /// Biegepunkt in der Mitte der ausgewählten Linie, neben der Beschriftung. Gewinkelte
    /// Beziehungen haben dort ihr Mittelstück.
    pub fn middle_grip(&self) -> Option<MiddleGrip> {
        let (target, c) = self.handle_curve()?;
        let shape = self.sel_shape().unwrap_or(LineShape::Curve);
        if shape == LineShape::Elbow {
            return None;
        }
        let pts = match target {
            BendTarget::Arrow(_) => self.sel_arrow_points()?,
            BendTarget::Node(id) => {
                let path = self.layout.path(id)?;
                path.iter().flat_map(|c| bezier_points(c.map(|(x, y)| self.s(x, y)), 24)).collect()
            }
        };
        // zu kurz: die Griffe an den Enden brauchen den Platz
        if pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() < 34.0 {
            return None;
        }
        // einteilige Kurve: genau die Stelle `t`, sonst der Anteil der Länge
        let single = match target {
            BendTarget::Arrow(i) => self.arrow_path(i).is_some_and(|p| p.len() == 1),
            BendTarget::Node(id) => self.layout.path(id).is_some_and(|p| p.len() == 1),
        };
        let on = |t: f32| if shape == LineShape::Curve && single { bezier_at(c, t) } else { polyline_at(&pts, t) };
        let label = match target {
            BendTarget::Arrow(i) => self.arrow_label(i, &pts),
            BendTarget::Node(_) => None,
        };
        let free = |p: Pos2| label.is_none_or(|r| clear_of(r, p));
        let steps = (0..=17).map(|k| 0.5 + 0.02 * k as f32).chain((1..=17).map(|k| 0.5 - 0.02 * k as f32));
        if let Some(t) = steps.into_iter().find(|&t| free(on(t))) {
            return Some(MiddleGrip { t, on_line: on(t), at: on(t) });
        }
        let r = label?;
        Some(MiddleGrip { t: 0.5, on_line: on(0.5), at: pos2(r.center().x, r.bottom() + 16.0) })
    }
}

/// Punkt einer kubischen Kurve bei `t`.
fn bezier_at(c: [Pos2; 4], t: f32) -> Pos2 {
    let q = mindfrei_core::route::at(&c.map(|p| (p.x, p.y)), t);
    pos2(q.0, q.1)
}

/// Genug Abstand zur Beschriftung, damit beide Griffe einzeln zu fassen sind.
fn clear_of(label: Rect, p: Pos2) -> bool {
    !label.expand(9.0).contains(p) && label.center().distance(p) > 25.0
}
