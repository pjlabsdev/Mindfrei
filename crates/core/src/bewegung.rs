//! Kontinuierliche Kollisionsprüfung in Dokumentkoordinaten.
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
mod tests {
    use super::*;
    fn f(x: f64, y: f64) -> Flaeche {
        Flaeche::neu(x, y, 20., 20.)
    }
    fn nahe(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}")
    }
    #[test]
    fn schneller_sprung() {
        let m = verschiebe(
            &[f(0., 0.)],
            &[Flaeche::neu(100., -1., 0.01, 100.)],
            (9000., 0.),
            6.,
        )
        .unwrap();
        nahe(m.versatz.0, 74.);
        assert_eq!(m.kontakt, Some((0, 0)));
    }
    #[test]
    fn kind_stoppt_gruppe() {
        let m = verschiebe(&[f(0., 0.), f(55., 60.)], &[f(120., 60.)], (300., 0.), 5.).unwrap();
        nahe(m.versatz.0, 40.);
        assert_eq!(m.kontakt, Some((1, 0)));
    }
    #[test]
    fn zwischenraum_bleibt_frei() {
        let m = verschiebe(&[f(0., 0.), f(0., 80.)], &[f(100., 40.)], (300., 0.), 5.).unwrap();
        assert_eq!(m.versatz, (300., 0.));
        assert_eq!(m.kontakt, None);
    }
    #[test]
    fn gleiten_bis_zur_zweiten_wand() {
        let m = verschiebe(
            &[f(0., 0.)],
            &[
                Flaeche::neu(80., 0., 20., 300.),
                Flaeche::neu(0., 120., 300., 10.),
            ],
            (200., 200.),
            4.,
        )
        .unwrap();
        nahe(m.bis_kontakt.0, 56.);
        nahe(m.versatz.0, 56.);
        nahe(m.versatz.1, 96.);
    }
    #[test]
    fn entlang_der_wand_und_wieder_weg() {
        let m = verschiebe(&[f(50., 0.)], &[f(75., 0.)], (35., 12.), 5.).unwrap();
        assert_eq!(m.versatz, (0., 12.));
        let n = verschiebe(&[f(50., 12.)], &[f(75., 0.)], (-35., 0.), 5.).unwrap();
        assert_eq!(n.versatz, (-35., 0.));
    }
    #[test]
    fn vorhandene_ueberschneidung_loesen() {
        let a = [f(0., 0.)];
        let b = [f(17., 0.)];
        assert_eq!(
            verschiebe(&a, &b, (-50., 0.), 5.).unwrap().versatz,
            (-50., 0.)
        );
        assert_eq!(verschiebe(&a, &b, (5., 0.), 5.).unwrap().versatz, (0., 0.));
    }
    #[test]
    fn enger_start() {
        let m = verschiebe(&[f(0., 0.)], &[f(22., 0.)], (20., 6.), 8.).unwrap();
        assert_eq!(m.versatz, (0., 6.));
    }
    #[test]
    fn ungueltig() {
        assert!(verschiebe(&[], &[], (0., 0.), 0.).is_none());
        assert!(verschiebe(&[f(0., 0.)], &[], (0., f64::NAN), 2.).is_none());
    }
    #[test]
    fn zufaellige_wege() {
        let mut seed = 323_u64;
        let mut rnd = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as f64 / u32::MAX as f64
        };
        for _ in 0..1000 {
            let g = [f(0., 0.), f(40., 40.)];
            let fest: Vec<_> = (0..8)
                .map(|_| {
                    f(
                        if rnd() < 0.5 {
                            -80. - rnd() * 150.
                        } else {
                            90. + rnd() * 150.
                        },
                        rnd() * 300. - 150.,
                    )
                })
                .collect();
            let m =
                verschiebe(&g, &fest, (rnd() * 1000. - 500., rnd() * 1000. - 500.), 6.).unwrap();
            for (a, b) in [((0., 0.), m.bis_kontakt), (m.bis_kontakt, m.versatz)] {
                for i in 0..=50 {
                    let t = i as f64 / 50.;
                    for k in g {
                        let q = k.versetzt((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
                        for r in &fest {
                            assert!(
                                q.rechts() + 5.999999 <= r.x
                                    || q.unten() + 5.999999 <= r.y
                                    || q.x >= r.rechts() + 5.999999
                                    || q.y >= r.unten() + 5.999999
                            );
                        }
                    }
                }
            }
        }
    }
}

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

/// Die erste Fläche ist der Ausrichtungsanker. Erst ausrichten, dann die
/// ganze Gruppe gegen Hindernisse prüfen. Verdeckte Hilfslinien unterdrücken.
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
    let zug = verschiebe(gruppe, fest, ziel, abstand)?;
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

#[cfg(test)]
mod hilfstests {
    use super::*;
    fn f(x: f64, y: f64) -> Flaeche {
        Flaeche::neu(x, y, 20., 20.)
    }
    #[test]
    fn kreisgrenze() {
        assert_eq!(
            kreise_ueberlappen((0., 0.), 10., (9., 12.), 16., 4.),
            Some(false)
        );
        assert_eq!(
            kreise_ueberlappen((0., 0.), 10., (9., 12.), 16., 4.1),
            Some(true)
        );
    }
    #[test]
    fn ideale_position() {
        let g = [f(0., 0.)];
        let fest = [f(50., 0.), f(50., 20.), f(28., 0.)];
        assert_eq!(freie_position(&g, &fest, (55., 0.), 1.), Some((71., 0.)));
        assert_eq!(
            freie_position(&g, &fest, (15., 100.), 1.),
            Some((15., 100.))
        );
    }
    #[test]
    fn exakt_passende_luecke() {
        assert_eq!(
            freie_position(&[f(0., 0.)], &[f(0., 0.), f(42., 0.)], (19., 0.), 1.),
            Some((21., 0.))
        );
    }
    #[test]
    fn hilfslinie() {
        let a = ausrichten(&[f(0., 0.)], &[f(140., 30.)], (45., 28.), 5., 3.).unwrap();
        assert_eq!(a.zug.versatz, (45., 30.));
        assert!(a.senkrecht.is_none());
        assert_eq!(a.waagerecht.unwrap().pos, 30.);
    }
    #[test]
    fn schutz_vor_einrasten() {
        let a = ausrichten(&[f(0., 0.)], &[f(80., 0.)], (78., 0.), 5., 4.).unwrap();
        assert!(a.senkrecht.is_none());
        assert!((a.zug.versatz.0 - 55.).abs() < 1e-6);
    }
    #[test]
    fn andocken() {
        let z = [(f(0., 0.), 1), (f(10., 0.), 2)];
        assert_eq!(andockziel((12., 10.), &z, 2.), Some(1));
        assert_eq!(andockziel((-1., 10.), &z, 2.), Some(0));
        assert_eq!(andockziel((-4., 10.), &z, 2.), None);
    }
}
