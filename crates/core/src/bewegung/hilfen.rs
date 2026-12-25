//! Hilfslinien, freie Plätze, Ausrichten und Andocken.

use super::*;

/// Farbe und Strichmuster eines beobachteten Hilfslinien-Zeichenpfads.
pub const HILFSFARBE: [u8; 3] = [30, 144, 255];

pub const STRICHMUSTER: [f64; 2] = [6., 2.];

/// Abstandstest für zwei runde Elemente. Das letzte Argument wird wie
/// die beiden Durchmesser vor dem Vergleich halbiert.
pub fn kreise_ueberlappen(
    a: (f64, f64),
    da: f64,
    b: (f64, f64),
    db: f64,
    zuschlag: f64,
) -> Option<bool> {
    if ![da, db, zuschlag].iter().all(|v| (0.0..=1e12).contains(v))
        || ![a.0, a.1, b.0, b.1].iter().all(|v| v.abs() <= 1e12)
    {
        return None;
    }
    Some((a.0 - b.0).hypot(a.1 - b.1) < da * 0.5 + db * 0.5 + zuschlag * 0.5)
}

/// Für neu platzierte oder schon überlappende Elemente, nicht als Ersatz
/// für die Wegprüfung beim Ziehen. Liefert den kürzesten freien Achsenversatz.
pub fn freie_position(
    gruppe: &[Flaeche],
    fest: &[Flaeche],
    wunsch: (f64, f64),
    p: f64,
) -> Option<(f64, f64)> {
    if gruppe.is_empty()
        || !(0.0..=1e12).contains(&p)
        || !gruppe.iter().chain(fest).all(|a| a.gueltig())
        || ![wunsch.0, wunsch.1].iter().all(|n| n.abs() <= 1e12)
    {
        return None;
    }
    let mut x = Vec::new();
    let mut y = Vec::new();
    for a in gruppe {
        let a = a.versetzt(wunsch);
        for b in fest {
            let (l, r, o, u) = (
                b.x - a.rechts() - p,
                b.rechts() - a.x + p,
                b.y - a.unten() - p,
                b.unten() - a.y + p,
            );
            if o < 0. && u > 0. {
                x.push((l, r));
            }
            if l < 0. && r > 0. {
                y.push((o, u));
            }
        }
    }
    fn korrektur(mut intervalle: Vec<(f64, f64)>) -> f64 {
        intervalle.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut aktuell: Option<(f64, f64)> = None;
        for (l, r) in intervalle {
            if let Some((a, b)) = aktuell {
                if l < b {
                    aktuell = Some((a, b.max(r)));
                    continue;
                }
                if a < 0. && b > 0. {
                    break;
                }
            }
            aktuell = Some((l, r));
        }
        match aktuell {
            Some((l, r)) if l < 0. && r > 0. => {
                if -l < r {
                    l
                } else {
                    r
                }
            }
            _ => 0.,
        }
    }
    let (dx, dy) = (korrektur(x), korrektur(y));
    Some(if dx.abs() < dy.abs() {
        (wunsch.0 + dx, wunsch.1)
    } else {
        (wunsch.0, wunsch.1 + dy)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hilfe {
    pub pos: f64,
    pub von: f64,
    pub bis: f64,
    pub ziel: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ausrichtung {
    pub zug: Bewegung,
    pub senkrecht: Option<Hilfe>,
    pub waagerecht: Option<Hilfe>,
}

/// Hat die Gruppe an der Stelle `d` zu allen festen Flächen genug Abstand?
pub fn frei(gruppe: &[Flaeche], fest: &[Flaeche], d: (f64, f64), abstand: f64) -> bool {
    let p = abstand - 1e-6;
    gruppe.iter().map(|a| a.versetzt(d)).all(|a| fest.iter().all(|b| a.x >= b.rechts() + p || b.x >= a.rechts() + p || a.y >= b.unten() + p || b.y >= a.unten() + p))
}

/// Die erste Fläche ist der Ausrichtungsanker. Erst ausrichten, dann die
/// ganze Gruppe gegen Hindernisse prüfen; über ein Hindernis geht es nur mit
/// einem Sprung an eine freie Stelle. Verdeckte Hilfslinien unterdrücken.
pub fn ausrichten(
    gruppe: &[Flaeche],
    fest: &[Flaeche],
    delta: (f64, f64),
    abstand: f64,
    toleranz: f64,
) -> Option<Ausrichtung> {
    if !(0.0..=1e12).contains(&toleranz) || ![delta.0, delta.1].iter().all(|n| n.abs() <= 1e12) {
        return None;
    }
    let a = *gruppe.first()?;
    let kandidat = |x: bool| {
        let werte = |b: Flaeche| {
            if x {
                [b.x, b.x + b.breite / 2., b.rechts()]
            } else {
                [b.y, b.y + b.hoehe / 2., b.unten()]
            }
        };
        let mut best = None;
        let mut min = f64::INFINITY;
        let ursprung = werte(a);
        let d = if x { delta.0 } else { delta.1 };
        let toleranz = if d == 0.0 { 0.0 } else { toleranz };
        for (i, &b) in fest.iter().enumerate() {
            for (start, ziel) in ursprung.into_iter().zip(werte(b)) {
                let soll = ziel - start;
                let fehler = (soll - d).abs();
                if fehler <= toleranz && fehler < min {
                    best = Some((soll, ziel, i));
                    min = fehler;
                }
            }
        }
        best
    };
    let x = kandidat(true);
    let y = kandidat(false);
    let ziel = (x.map_or(delta.0, |t| t.0), y.map_or(delta.1, |t| t.0));
    let mut zug = verschiebe(gruppe, fest, ziel, abstand)?;
    // Hinter dem Hindernis ist Platz: dorthin springen, statt davor stehen zu bleiben.
    if zug.kontakt.is_some() && frei(gruppe, fest, ziel, abstand) {
        zug = Bewegung { bis_kontakt: ziel, versatz: ziel, kontakt: None };
    }
    let k = a.versetzt(zug.versatz);
    let senkrecht = x.and_then(|(d, pos, i)| {
        ((zug.versatz.0 - d).abs() < 1e-7).then(|| Hilfe {
            pos,
            von: k.y.min(fest[i].y),
            bis: k.unten().max(fest[i].unten()),
            ziel: i,
        })
    });
    let waagerecht = y.and_then(|(d, pos, i)| {
        ((zug.versatz.1 - d).abs() < 1e-7).then(|| Hilfe {
            pos,
            von: k.x.min(fest[i].x),
            bis: k.rechts().max(fest[i].rechts()),
            ziel: i,
        })
    });
    Some(Ausrichtung {
        zug,
        senkrecht,
        waagerecht,
    })
}

/// Aufrufer übergibt nur gültige Ziele, ohne den bewegten Teilbaum.
/// Die Sortierung bevorzugt Treffer im Thema, dann den geringsten Abstand,
/// bei Gleichstand die tiefere Ebene und zuletzt die Eingabereihenfolge.
pub fn andockziel(zeiger: (f64, f64), ziele: &[(Flaeche, usize)], radius: f64) -> Option<usize> {
    if !(0.0..=1e12).contains(&radius) || !zeiger.0.is_finite() || !zeiger.1.is_finite() {
        return None;
    }
    let mut best = None;
    let mut dist = f64::INFINITY;
    let mut tiefe = 0;
    for (i, &(r, ebene)) in ziele.iter().enumerate() {
        if !r.gueltig() {
            continue;
        }
        let dx = zeiger.0 - zeiger.0.clamp(r.x, r.rechts());
        let dy = zeiger.1 - zeiger.1.clamp(r.y, r.unten());
        let d = dx.hypot(dy);
        if d <= radius && (d < dist || (d == dist && ebene > tiefe)) {
            best = Some(i);
            dist = d;
            tiefe = ebene
        }
    }
    best
}
