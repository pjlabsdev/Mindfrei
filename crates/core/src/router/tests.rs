use super::*;

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

fn hits(p: &Path, rs: &[Rect]) -> bool {
    p.iter().any(|c| crate::route::sample(c, 30).iter().any(|&(x, y)| rs.iter().any(|q| q.contains(x, y))))
}

#[test]
fn goes_around_a_wall() {
    let from = r(0.0, 0.0, 60.0, 30.0);
    let to = r(400.0, 0.0, 60.0, 30.0);
    let wall = r(180.0, -150.0, 40.0, 330.0);
    let scene = Scene { rects: &[from, to, wall], lines: &[] };
    let p = connect(&scene, from, to, [false; 4], [false; 4]).expect("Weg");
    assert!(!hits(&p, &[wall]), "{p:?}");
    let end = p.last().unwrap()[3];
    let near = grow(to, 6.0).contains(end.0, end.1) && !to.contains(end.0, end.1);
    assert!(near, "endet am Rand des Ziels: {end:?}");
}

#[test]
fn avoids_crossing_when_cheap() {
    let from = r(0.0, 0.0, 60.0, 30.0);
    let to = r(300.0, 0.0, 60.0, 30.0);
    // kurze Linie quer zwischen beiden, Umweg ist billig
    let lines = [((180.0, -30.0), (180.0, 60.0))];
    let scene = Scene { rects: &[from, to], lines: &lines };
    let p = connect(&scene, from, to, [false; 4], [false; 4]).unwrap();
    let crosses = p.iter().any(|c| crate::route::sample(c, 40).windows(2).any(|w| (w[0].0 - 180.0) * (w[1].0 - 180.0) <= 0.0 && w[0].1 > -30.0 && w[0].1 < 60.0));
    assert!(!crosses, "{p:?}");
}

/// Fälle aus der Prüfung: Glättung darf keine neue Kreuzung erzeugen; nahe Punkte
/// schließen an der gewählten Startstelle an, nicht quer durch das Ziel.
#[test]
fn smoothing_keeps_crossings_and_near_ports() {
    let cr = |p: &Path, a: P, b: P| p.iter().any(|c| crate::route::sample(c, 40).windows(2).any(|w| crate::route::seg_cross(w[0], w[1], a, b)));
    let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(500.0, 0.0, 80.0, 30.0));
    let wall = r(220.0, -170.0, 40.0, 370.0);
    let seg = ((150.0, -89.0), (110.0, 42.0));
    let p = connect(&Scene { rects: &[from, to, wall], lines: &[seg] }, from, to, [false; 4], [false; 4]).unwrap();
    assert!(!cr(&p, seg.0, seg.1), "{p:?}");
    let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(-90.0, -5.0, 80.0, 30.0));
    let p = connect(&Scene { rects: &[from, to], lines: &[((-5.0, 10.0), (-5.0, 15.0))] }, from, to, [false; 4], [false; 4]).unwrap();
    let inner = grow(to, -1.0);
    assert!(!hits(&p, &[inner]), "{p:?}");
}

#[test]
fn branch_keeps_ends_and_directions() {
    let parent = r(0.0, 0.0, 80.0, 30.0);
    let child = r(300.0, 200.0, 80.0, 30.0);
    let block = r(150.0, 60.0, 260.0, 100.0);
    let scene = Scene { rects: &[parent, child, block], lines: &[] };
    let a = (80.0, 15.0);
    let b = (300.0, 215.0);
    let p = branch(&scene, a, (1.0, 0.0), parent, b, (1.0, 0.0), child).unwrap();
    assert_eq!(p[0][0], a);
    assert_eq!(p.last().unwrap()[3], b);
    assert!(!hits(&p, &[block]), "{p:?}");
    // waagrecht aus dem Elternpunkt
    assert!((p[0][1].1 - a.1).abs() < 0.01);
}
