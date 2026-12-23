use super::sheets::{placement, prepare};
use super::*;
use crate::page::MM_TO_PT;

/// Ein PDF mit leeren Seiten dieser Größen (mm).
fn pdf(sizes: &[(f32, f32)]) -> Vec<u8> {
    use pdf_writer::{Content, Pdf, Rect, Ref};
    let mut out = Pdf::new();
    out.catalog(Ref::new(1)).pages(Ref::new(2));
    let ids: Vec<(Ref, Ref)> = (0..sizes.len() as i32).map(|i| (Ref::new(3 + 2 * i), Ref::new(4 + 2 * i))).collect();
    out.pages(Ref::new(2)).kids(ids.iter().map(|i| i.0)).count(sizes.len() as i32);
    for (&(page, content), &(w, h)) in ids.iter().zip(sizes) {
        out.page(page).media_box(Rect::new(0.0, 0.0, w * MM_TO_PT, h * MM_TO_PT)).parent(Ref::new(2)).contents(content);
        let mut c = Content::new();
        c.rect(10.0, 10.0, 50.0, 20.0).fill_nonzero();
        out.stream(content, &c.finish());
    }
    out.finish()
}

fn sizes(pdf: &[u8]) -> Vec<(i32, i32)> {
    let d = lopdf::Document::load_mem(pdf).unwrap();
    let mm = |v: f32| (v / MM_TO_PT).round() as i32;
    d.get_pages()
        .values()
        .map(|&p| {
            let b = d.get_dictionary(p).unwrap().get(b"MediaBox").unwrap().as_array().unwrap();
            (mm(b[2].as_float().unwrap()), mm(b[3].as_float().unwrap()))
        })
        .collect()
}

#[test]
fn every_page_on_the_same_upright_sheet() {
    // Hoch- und Querformat gemischt, wie bei „Alles drucken“
    let (out, media) = prepare(&pdf(&[(297.0, 210.0), (210.0, 297.0), (420.0, 297.0)]), None, Fit::Shrink).unwrap();
    assert_eq!(media.id, Some("A4"));
    assert_eq!(sizes(&out), [(210, 297); 3]);
    // Map ohne Blatt: A4
    assert_eq!(prepare(&pdf(&[(333.0, 111.0)]), None, Fit::Shrink).unwrap().1.id, Some("A4"));
    // ausdrücklich gewähltes Papier
    let (out, media) = prepare(&pdf(&[(841.0, 594.0)]), Some("A3"), Fit::Shrink).unwrap();
    assert_eq!((media.id, sizes(&out)), (Some("A3"), vec![(297, 420)]));
    assert!(prepare(b"kein PDF", None, Fit::Shrink).is_err());
}

#[test]
fn pages_stay_on_the_sheet() {
    let (w, h) = (210.0 * MM_TO_PT, 297.0 * MM_TO_PT);
    let corners = |b: [f32; 4]| {
        let m = placement(b, (w, h), Fit::Shrink);
        [(b[0], b[1]), (b[0] + b[2], b[1]), (b[0], b[1] + b[3]), (b[0] + b[2], b[1] + b[3])].map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]))
    };
    for b in [[0.0, 0.0, w, h], [0.0, 0.0, h, w], [30.0, -20.0, 5000.0, 900.0], [5.0, 5.0, 100.0, 4000.0], [0.0, 0.0, 200.0, 100.0]] {
        for (x, y) in corners(b) {
            assert!((-0.1..=w + 0.1).contains(&x) && (-0.1..=h + 0.1).contains(&y), "{b:?}: {x} {y}");
        }
    }
    // gleiche Größe: weder verkleinert noch verschoben
    assert_eq!(placement([0.0, 0.0, w, h], (w, h), Fit::Shrink), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    // „An das Papier anpassen“ vergrößert bis an den Rand, „Tatsächliche Größe“ ändert nie etwas
    let z = placement([0.0, 0.0, 100.0, 200.0], (w, h), Fit::Fill)[0];
    assert!((z * 200.0 - (h - 10.0 * MM_TO_PT)).abs() < 0.1, "{z}");
    assert_eq!(placement([0.0, 0.0, 5000.0, 9000.0], (w, h), Fit::Actual)[0], 1.0);
    // kleine Seiten bleiben, wie sie sind
    assert_eq!(placement([0.0, 0.0, 100.0, 200.0], (w, h), Fit::Shrink)[0], 1.0);
    // quer: links oben auf der Seite liegt am Blatt links unten
    let turned = corners([0.0, 0.0, h, w]);
    assert!(turned[2].0.abs() < 0.1 && turned[2].1.abs() < 0.1, "{turned:?}");
}

#[test]
fn job_titles_are_one_short_line() {
    assert_eq!(clean_title("Plan\n2027"), "Plan 2027");
    assert_eq!(clean_title(" \n"), "Mindfrei");
    assert_eq!(clean_title(&"ä".repeat(300)).chars().count(), 80);
}

#[cfg(unix)]
mod unix {
    use super::super::cups::*;
    use super::*;

    #[test]
    fn reads_lpstat() {
        let details = "printer HP_Laser is idle.  enabled since Tue\n\tForm mounted:\n\tDescription: HP LaserJet im Büro\n\tLocation: 2. Stock\nprinter PDF disabled since Mon -\n\treason unknown\n\tDescription: \n";
        let v = parse("HP_Laser\nEPSON_WF_Series\n", details, "system default destination: HP_Laser\n");
        assert_eq!(v.iter().map(|p| p.ready).collect::<Vec<_>>(), [Some(true), None, Some(false)]);
        let short: Vec<_> = v.iter().map(|p| (p.name.as_str(), p.label.as_str(), p.default)).collect();
        assert_eq!(short, [("HP_Laser", "HP LaserJet im Büro", true), ("EPSON_WF_Series", "EPSON WF Series", false), ("PDF", "PDF", false)]);
        assert!(parse("", "", "no system default destination\n").is_empty());
    }

    #[test]
    fn options_for_lp() {
        let job = Job { printer: "HP_Laser".into(), title: "-o böse".into(), copies: 3, sides: Sides::LongEdge, collate: true, grey: false, paper: None, fit: Fit::Shrink };
        let media = |id: &str| prepare(&pdf(&[(100.0, 100.0)]), Some(id), Fit::Shrink).unwrap().1;
        let a = args(&job, &media("A4"));
        assert_eq!(&a[..6], ["-d", "HP_Laser", "-n", "3", "-t", "-o böse"]);
        assert!(a.contains(&"media=A4".into()) && a.contains(&"sides=two-sided-long-edge".into()));
        assert!(a.contains(&"collate=true".into()) && !a.iter().any(|x| x.starts_with("print-color-mode")));
        let b = args(&Job { collate: false, grey: true, ..job }, &media("A4"));
        assert!(b.contains(&"collate=false".into()) && b.contains(&"print-color-mode=monochrome".into()));
        assert_eq!(printer_page("HP Büro"), "http://localhost:631/printers/HP%20B%C3%BCro");
        assert_eq!(media_name(&media("B5")), "iso_b5_176x250mm");
        assert_eq!(media_name(&media("ANSI-C")), "Custom.431.8x558.8mm");
    }

    #[test]
    fn slow_and_missing_programs() {
        let mut c = std::process::Command::new("sleep");
        c.arg("30");
        let t = std::time::Instant::now();
        assert!(run(c, None, std::time::Duration::from_millis(100)).is_err());
        assert!(t.elapsed().as_secs() < 10);
        let e = run(std::process::Command::new("gibt-es-nicht-xyz"), None, std::time::Duration::from_secs(5)).unwrap_err();
        assert!(e.contains("CUPS"), "{e}");
        // ein Programm, das seine Eingabe nicht liest
        assert_eq!(run(std::process::Command::new("true"), Some(&vec![0; 4 << 20]), std::time::Duration::from_secs(5)), Ok(String::new()));
    }
}

/// Echter Druck: `MINDFREI_TEST_PRINTER` nennt einen Drucker, der in eine Datei schreibt.
/// `MINDFREI_TEST_PRINTER=PDF cargo test -p mindfrei-ui-egui real_printer -- --ignored`
#[test]
#[ignore]
fn real_printer() {
    let name = std::env::var("MINDFREI_TEST_PRINTER").expect("MINDFREI_TEST_PRINTER fehlt");
    let all = printers().unwrap();
    println!("{all:#?}");
    assert!(all.iter().any(|p| p.name == name), "{name} fehlt in der Liste");
    let job = Job { printer: name, title: "Mindfrei Testseite".into(), copies: 1, sides: Sides::One, collate: true, grey: false, paper: None, fit: Fit::Shrink };
    submit(&pdf(&[(297.0, 210.0), (210.0, 297.0)]), &job).unwrap();
    // unbekannter Drucker: ein Fehler, kein anderer Drucker
    assert!(submit(&pdf(&[(210.0, 297.0)]), &Job { printer: "Gibt-es-nicht".into(), ..job }).is_err());
}
