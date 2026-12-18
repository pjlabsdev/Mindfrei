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
