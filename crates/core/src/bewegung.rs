//! Kontinuierliche Kollisionsprüfung in Dokumentkoordinaten.

mod hilfen;
pub use hilfen::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flaeche {
    pub x: f64,
    pub y: f64,
    pub breite: f64,
    pub hoehe: f64,
}
impl Flaeche {
    pub fn neu(x: f64, y: f64, breite: f64, hoehe: f64) -> Self {
        Self {
            x,
            y,
            breite,
            hoehe,
        }
    }
    pub fn versetzt(self, d: (f64, f64)) -> Self {
        Self {
            x: self.x + d.0,
            y: self.y + d.1,
            ..self
        }
    }
    fn gueltig(self) -> bool {
        [self.x, self.y, self.breite, self.hoehe]
            .iter()
            .all(|v| v.abs() <= 1e12)
            && self.breite >= 0.001
            && self.hoehe >= 0.001
    }
    fn rechts(self) -> f64 {
        self.x + self.breite
    }
    fn unten(self) -> f64 {
        self.y + self.hoehe
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bewegung {
    /// Versatz bis zur ersten Berührung, andernfalls der ganze Weg.
    pub bis_kontakt: (f64, f64),
    /// Gesamtversatz einschließlich Gleiten.
    pub versatz: (f64, f64),
    /// Indizes im bewegten und im festen Ausschnitt beim ersten Kontakt.
    pub kontakt: Option<(usize, usize)>,
}
fn fenster(min: f64, max: f64, d: f64) -> Option<(f64, f64)> {
    if d > 0. {
        Some((min / d, max / d))
    } else if d < 0. {
        Some((max / d, min / d))
    } else if min < 0. && max > 0. {
        Some((f64::NEG_INFINITY, f64::INFINITY))
    } else {
        None
    }
}
// Das bewegte Rechteck auf einen Punkt reduzieren und das feste entsprechend erweitern.
fn treffer(a: Flaeche, b: Flaeche, d: (f64, f64), abstand: f64) -> Option<(f64, bool, bool)> {
    let (l, r, o, u) = (
        b.x - a.rechts(),
        b.rechts() - a.x,
        b.y - a.unten(),
        b.unten() - a.y,
    );
    let luft = l.max(-r).max(o).max(-u);
    if luft < 0. {
        // Bei bestehender Überdeckung nur Bewegungen tiefer in das Objekt sperren.
        let sx = (l > -r && d.0 > 0.) || (l < -r && d.0 < 0.);
        let sy = (o > -u && d.1 > 0.) || (o < -u && d.1 < 0.);
        return (sx || sy).then_some((0., sx, sy));
    }
    // Bereits eng stehende Knoten nicht beim ersten Klick versetzen.
    let p = abstand.min(luft);
    let (tx, ex) = fenster(l - p, r + p, d.0)?;
    let (ty, ey) = fenster(o - p, u + p, d.1)?;
    let t = tx.max(ty);
    if !(0.0..1.0).contains(&t) || t >= ex.min(ey) {
        return None;
    }
    Some((t, tx >= ty, ty >= tx))
}
/// Prüft den gesamten Mausweg. Die Gruppe darf nicht erneut in fest vorkommen.
/// Ungültige Eingaben liefern None. Ein blockierter Zug ist ein gültiges Ergebnis.
pub fn verschiebe(
    gruppe: &[Flaeche],
    fest: &[Flaeche],
    wunsch: (f64, f64),
    abstand: f64,
) -> Option<Bewegung> {
    if gruppe.is_empty()
        || !(0.0..=1e12).contains(&abstand)
        || ![wunsch.0, wunsch.1].iter().all(|v| v.abs() <= 1e12)
        || !gruppe.iter().chain(fest).all(|a| a.gueltig())
    {
        return None;
    }
    let mut weg = (0., 0.);
    let mut rest = wunsch;
    let mut kontakt = None;
    let mut bis_kontakt = wunsch;
    // Nach dem ersten Kontakt bleibt höchstens eine freie Achse.
    for _ in 0..2 {
        if rest == (0., 0.) {
            break;
        }
        let mut t = 1.;
        let (mut sx, mut sy) = (false, false);
        let mut paar = None;
        for (i, a) in gruppe.iter().enumerate() {
            let a = a.versetzt(weg);
            let links = a.x + rest.0.min(0.) - abstand;
            let oben = a.y + rest.1.min(0.) - abstand;
            let rechts = a.rechts() + rest.0.max(0.) + abstand;
            let unten = a.unten() + rest.1.max(0.) + abstand;
            for (j, &b) in fest.iter().enumerate() {
                if b.x > rechts || b.rechts() < links || b.y > unten || b.unten() < oben {
                    continue;
                }
                if let Some((zeit, x, y)) = treffer(a, b, rest, abstand) {
                    if zeit < t {
                        t = zeit;
                        sx = x;
                        sy = y;
                        paar = Some((i, j));
                    } else if zeit == t {
                        sx |= x;
                        sy |= y;
                    }
                }
            }
        }
        let anteil = |v: f64, blockiert: bool| {
            let wert = v * t;
            if blockiert && t > 0. {
                wert.signum() * (wert.abs() - 1e-8).max(0.)
            } else {
                wert
            }
        };
        weg.0 += anteil(rest.0, sx);
        weg.1 += anteil(rest.1, sy);
        if paar.is_none() {
            break;
        }
        if kontakt.is_none() {
            kontakt = paar;
            bis_kontakt = weg
        }
        rest = (
            if sx { 0. } else { wunsch.0 - weg.0 },
            if sy { 0. } else { wunsch.1 - weg.1 },
        );
    }
    Some(Bewegung {
        bis_kontakt,
        versatz: weg,
        kontakt,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hilfstests;
