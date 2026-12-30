use super::*;

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

fn end(rect: Rect, gap: f32) -> End {
    End { rect, busy: [false; 4], used: Vec::new(), gap, round: false, corner: 0.0, fixed: None }
}

fn join(scene: &Scene, from: Rect, to: Rect) -> Option<Path> {
    connect(scene, &end(from, 0.0), &end(to, 4.0), false)
}

fn hits(p: &Path, rs: &[Rect]) -> bool {
    p.iter().any(|c| crate::route::sample(c, 30).iter().any(|&(x, y)| rs.iter().any(|q| q.contains(x, y))))
}

#[test]
fn goes_around_a_wall() {
    let from = r(0.0, 0.0, 60.0, 30.0);
    let to = r(400.0, 0.0, 60.0, 30.0);
    let wall = r(180.0, -150.0, 40.0, 330.0);
    let scene = Scene { rects: &[from, to, wall], frames: &[], lines: &[] };
    let p = join(&scene, from, to).expect("Weg");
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
    let scene = Scene { rects: &[from, to], frames: &[], lines: &lines };
    let p = join(&scene, from, to).unwrap();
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
    let p = join(&Scene { rects: &[from, to, wall], frames: &[], lines: &[seg] }, from, to).unwrap();
    assert!(!cr(&p, seg.0, seg.1), "{p:?}");
    let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(-90.0, -5.0, 80.0, 30.0));
    let p = join(&Scene { rects: &[from, to], frames: &[], lines: &[((-5.0, 10.0), (-5.0, 15.0))] }, from, to).unwrap();
    let inner = grow(to, -1.0);
    assert!(!hits(&p, &[inner]), "{p:?}");
}

#[test]
fn branch_keeps_ends_and_directions() {
    let parent = r(0.0, 0.0, 80.0, 30.0);
    let child = r(300.0, 200.0, 80.0, 30.0);
    let block = r(150.0, 60.0, 260.0, 100.0);
    let scene = Scene { rects: &[parent, child, block], frames: &[], lines: &[] };
    let a = (80.0, 15.0);
    let b = (300.0, 215.0);
    let p = branch(&scene, a, (1.0, 0.0), parent, b, (1.0, 0.0), child).unwrap();
    assert_eq!(p[0][0], a);
    assert_eq!(p.last().unwrap()[3], b);
    assert!(!hits(&p, &[block]), "{p:?}");
    // waagrecht aus dem Elternpunkt
    assert!((p[0][1].1 - a.1).abs() < 0.01);
}

/// Mehrere Beziehungen an derselben Seite setzen an verschiedenen Stellen an.
#[test]
fn shared_side_gets_separate_ports() {
    let (from, to) = (r(0.0, 0.0, 120.0, 40.0), r(400.0, 0.0, 120.0, 40.0));
    let scene = Scene { rects: &[from, to], frames: &[], lines: &[] };
    let free = join(&scene, from, to).unwrap()[0][0];
    let taken = End { used: vec![free], ..end(from, 0.0) };
    let next = connect(&scene, &taken, &end(to, 4.0), false).unwrap()[0][0];
    assert!(len(sub(free, next)) >= 7.0, "{free:?} {next:?}");
}

/// Ganz eingeschlossen: es gibt trotzdem einen Weg, und Kehren bekommen Platz für einen Bogen.
#[test]
fn enclosed_target_still_gets_a_path() {
    let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(400.0, 0.0, 80.0, 30.0));
    let ring = [r(360.0, -60.0, 160.0, 30.0), r(360.0, 60.0, 160.0, 30.0), r(340.0, -60.0, 20.0, 150.0), r(520.0, -60.0, 20.0, 150.0)];
    let rects: Vec<Rect> = ring.into_iter().chain([from, to]).collect();
    let p = join(&Scene { rects: &rects, frames: &[], lines: &[] }, from, to).expect("Weg");
    let pts: Vec<P> = p.iter().flat_map(|c| crate::route::sample(c, 40)).collect();
    assert_eq!(ring.iter().filter(|q| pts.iter().any(|&(x, y)| q.contains(x, y))).count(), 1, "{p:?}");
}

/// An einer Kapsel setzt die Linie auf der Rundung an, nicht daneben in der Luft.
#[test]
fn capsule_ends_stay_on_the_outline() {
    let e = End { corner: 20.0, ..end(r(0.0, 0.0, 120.0, 40.0), 0.0) };
    let right: Vec<P> = slots(&e, (400.0, 20.0), &[]).into_iter().filter(|s| s.side == 1).map(|s| s.at).collect();
    assert!(right.iter().any(|p| (p.1 - 20.0).abs() > 1.0), "{right:?}");
    for (x, y) in right {
        let d = y - 20.0;
        assert!((x - (100.0 + (400.0 - d * d).sqrt())).abs() < 0.01, "{x} {y}");
    }
}

/// Nach dem Einpassen springt die Krümmung an den Nähten nicht.
#[test]
fn bends_are_even_at_the_seams() {
    let pts: Vec<P> = (0..=40).map(|i| {
        let t = i as f32 / 40.0;
        (t * 300.0, 80.0 * (t * std::f32::consts::PI).sin() + 20.0 * (t * t * 6.0).sin())
    }).collect();
    let path = fit(&pts, unit(sub(pts[1], pts[0])), unit(sub(pts[39], pts[40])));
    assert!(path.len() > 1, "{path:?}");
    let bend = |c: [P; 4]| {
        let (u, v) = (sub(c[1], c[0]), sub(c[2], c[1]));
        2.0 / 3.0 * (u.0 * v.1 - u.1 * v.0) / len(u).powi(3)
    };
    for w in path.windows(2) {
        let [a, b, c, d] = w[0];
        let (l, r) = (-bend([d, c, b, a]), bend(w[1]));
        assert!(l * r <= 0.0 || (l - r).abs() < 0.01, "{l} {r}");
    }
}
