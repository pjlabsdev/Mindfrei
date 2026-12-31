use super::*;
use crate::app::*;
use mindfrei_core::export::Selection;

/// Links je Seite: Fläche und Ziel (Adresse oder Seitenzahl).
fn links(pdf: &[u8]) -> Vec<(u32, Area, String)> {
    let doc = Document::load_mem(pdf).unwrap();
    let pages = doc.get_pages();
    let mut out = Vec::new();
    for (k, &page) in &pages {
        let Ok(notes) = doc.get_dictionary(page).unwrap().get(b"Annots") else { continue };
        for n in notes.as_array().unwrap() {
            let d = doc.dereference(n).unwrap().1.as_dict().unwrap();
            let rect: Vec<f32> = d.get(b"Rect").unwrap().as_array().unwrap().iter().map(|v| v.as_float().unwrap()).collect();
            let to = match d.get(b"Dest") {
                Ok(dest) => {
                    let id = dest.as_array().unwrap()[0].as_reference().unwrap();
                    pages.iter().find(|p| *p.1 == id).unwrap().0.to_string()
                }
                Err(_) => String::from_utf8(d.get(b"A").unwrap().as_dict().unwrap().get(b"URI").unwrap().as_str().unwrap().to_vec()).unwrap(),
            };
            out.push((*k, rect.try_into().unwrap(), to));
        }
    }
    out
}

/// Zwei Seiten: eine Adresse, ein Link zur anderen Seite, einer ohne Ziel, einer mit Bild.
fn linked() -> Mindfrei {
    let mut m = Map::new("Mitte");
    let ids: Vec<NodeId> = ["Netz", "Seite", "Leer", "Datei"].iter().map(|t| m.add_child(m.root, t)).collect();
    let mut other = Map::new("Zweite");
    let goal = other.add_child(0, "Ziel");
    let uid = other.ensure_uid(goal);
    for (id, l) in ids.iter().zip(["https://example.org/a?b=1", &format!("#{uid}"), "#fehlt", "/tmp/gibt-es-nicht.txt"]) {
        m.nodes[*id].link = Some(l.into());
    }
    m.nodes[ids[0]].image = Some("clip:rocket".to_string().into());
    m.nodes[ids[0]].set_prop(mindfrei_core::imaging::P_IMG_ALT, Some("Eine Rakete"));
    m.pages.push(mindfrei_core::model::Page { title: "Zweite".into(), map: other });
    headless::app(m)
}

#[test]
fn links_of_a_pdf_can_be_clicked() {
    let mut app = linked();
    let all = Selection { scope: mindfrei_core::export::Scope::All, ..Default::default() };
    let pdf = app.export_pages("pdf", &all).unwrap().remove(0);
    let got = links(&pdf);
    let to: Vec<&str> = got.iter().map(|l| l.2.as_str()).collect();
    assert_eq!(to.len(), 2, "{got:?}");
    assert!(to.contains(&"https://example.org/a?b=1") && to.contains(&"2"), "{got:?}");
    // die Fläche liegt auf dem Blatt und ist so groß wie ein Punkt
    let doc = Document::load_mem(&pdf).unwrap();
    let sheet = doc.get_dictionary(doc.get_pages()[&1]).unwrap().get(b"MediaBox").unwrap().as_array().unwrap().iter().map(|v| v.as_float().unwrap()).collect::<Vec<_>>();
    for (_, [x0, y0, x1, y1], _) in &got {
        assert!(*x0 >= 0.0 && *y0 >= 0.0 && *x1 <= sheet[2] && *y1 <= sheet[3], "{got:?} {sheet:?}");
        assert!(x1 - x0 > 10.0 && y1 - y0 > 5.0 && x1 - x0 < sheet[2] * 0.9, "{got:?}");
    }
    // ohne die andere Seite gibt es das Ziel nicht
    let one = app.export_pages("pdf", &Selection::default()).unwrap().remove(0);
    assert_eq!(links(&one).len(), 1);
}

#[test]
fn a_matrix_runs_inside_out() {
    // erst verschieben, dann verdoppeln
    let m = then([1.0, 0.0, 0.0, 1.0, 5.0, 7.0], [2.0, 0.0, 0.0, 2.0, 1.0, 1.0]);
    assert_eq!(on(m, (1.0, 1.0)), (13.0, 17.0));
}

/// Auf einem Plakat liegt jede Stelle auf dem Blatt, das den Punkt zeigt; mehrere Seiten je Blatt gehen auch.
#[test]
fn links_follow_the_sheets() {
    let mut app = linked();
    let two = Selection { scope: mindfrei_core::export::Scope::All, per_sheet: 2, ..Default::default() };
    let got = links(&app.export_pages("pdf", &two).unwrap().remove(0));
    let to: Vec<&str> = got.iter().map(|l| l.2.as_str()).collect();
    assert!(to.len() == 2 && to.contains(&"1"), "{got:?}");
    if let Ok(dir) = std::env::var("PDF_OUT") {
        let all = Selection { scope: mindfrei_core::export::Scope::All, ..Default::default() };
        std::fs::write(format!("{dir}/a.pdf"), app.export_pages("pdf", &all).unwrap().remove(0)).unwrap();
        std::fs::write(format!("{dir}/b.pdf"), app.export_pages("pdf", &two).unwrap().remove(0)).unwrap();
    }
}

/// Auch Ansichten, die aus einzelnen Formen entstehen, behalten ihre Links; die Marken selbst verschwinden.
#[test]
fn every_view_keeps_its_links() {
    use mindfrei_core::export::View;
    let mut app = linked();
    let day = |app: &mut Mindfrei| {
        for id in app.s.map.preorder() {
            app.s.map.nodes[id].note = "Notiz".into();
            app.s.map.nodes[id].set_attr("Start", Some("2027-01-05"));
            app.s.map.nodes[id].set_attr("Ende", Some("2027-01-07"));
        }
    };
    day(&mut app);
    app.s.map.switch_page(1).unwrap();
    day(&mut app);
    app.s.map.switch_page(0).unwrap();
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm, View::Details, View::Slides] {
        let sel = Selection { scope: mindfrei_core::export::Scope::All, view, ..Default::default() };
        let pdf = app.export_pages("pdf", &sel).unwrap().remove(0);
        if let Ok(dir) = std::env::var("PDF_OUT") {
            std::fs::write(format!("{dir}/{view:?}.pdf"), &pdf).unwrap();
        }
        let got = links(&pdf);
        assert!(got.iter().any(|l| l.2.starts_with("https://")), "{view:?}: {got:?}");
        assert!(got.iter().any(|l| l.2.parse::<u32>().is_ok_and(|p| p > l.0)), "{view:?}: {got:?}");
        let doc = Document::load_mem(&pdf).unwrap();
        for s in doc.objects.values().filter_map(|o| o.as_stream().ok()) {
            let Ok(c) = Content::decode(&s.decompressed_content().unwrap_or_default()) else { continue };
            assert!((0..c.operations.len()).all(|i| read_mark(&c.operations[i..]).is_none()), "{view:?}");
        }
    }
}
