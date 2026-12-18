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
