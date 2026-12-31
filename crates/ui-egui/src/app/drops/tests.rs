use super::super::buttons::Probe;
use super::*;

fn branch(p: &Probe) -> (NodeId, Pos2) {
    let m = &p.app.s.map;
    let id = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Ast A").unwrap();
    let (x, y) = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    (id, p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(x, y) * p.app.zoom)
}

fn pictures(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let dir = std::env::temp_dir().join(format!("mindfrei-ablegen-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<PathBuf> = (0..3).map(|n| dir.join(format!("{n}.png"))).collect();
    for (n, f) in files.iter().enumerate() {
        image::RgbImage::from_pixel(4, 3, image::Rgb([n as u8 * 80, 0, 0])).save(f).unwrap();
    }
    (dir, files)
}

#[test]
fn several_pictures_on_a_topic_all_stay() {
    let mut p = Probe::new(0);
    p.frames(vec![], 8);
    let (id, at) = branch(&p);
    let (dir, files) = pictures("alle");
    let before = p.app.s.map.nodes[id].children.len();
    let undo = p.app.s.undo.len();
    p.app.take_files(files, Some(at));
    p.frames(vec![], 3);
    let m = &p.app.s.map;
    let new = &m.nodes[id].children[before..];
    assert_eq!(new.len(), 3);
    assert!(new.iter().all(|&c| m.nodes[c].image.is_some()) && m.nodes[id].image.is_none());
    assert_eq!(p.app.s.undo.len(), undo + 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn one_file_belongs_to_the_topic_below_it() {
    let mut p = Probe::new(0);
    p.frames(vec![], 8);
    let (id, at) = branch(&p);
    assert_ne!(p.app.s.sel, id);
    let (dir, files) = pictures("eins");
    p.app.take_files(vec![files[0].clone()], Some(at));
    assert!(p.app.s.map.nodes[id].image.is_some());
    // zweimal dieselbe Datei nimmt das Zeichen für den Anhang nicht wieder weg
    let undo = p.app.s.undo.len();
    for _ in 0..2 {
        p.app.take_files(vec![dir.join("Plan.pdf")], Some(at));
    }
    assert_eq!(p.app.s.undo.len(), undo + 1, "Link und Zeichen sind ein Schritt");
    let n = &p.app.s.map.nodes[id];
    assert!(n.link.as_deref().unwrap().ends_with("Plan.pdf") && n.icons.iter().filter(|i| *i == "attach").count() == 1);
    // in einer anderen Ansicht liegt unter dem Zeiger kein Thema der Mindmap
    p.app.view = View::Outline;
    p.app.s.sel = p.app.s.map.root;
    p.app.take_files(vec![files[1].clone()], Some(at));
    assert!(p.app.s.map.nodes[p.app.s.map.root].image.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_place_counts_even_when_it_arrives_later() {
    let mut p = Probe::new(0);
    p.frames(vec![], 8);
    let (id, at) = branch(&p);
    let (dir, files) = pictures("spaeter");
    p.app.dropped = Dropped { files: vec![files[0].clone()], since: p.ctx.input(|i| i.time), ..Default::default() };
    p.frame(vec![]);
    assert!(p.app.s.map.nodes.iter().all(|n| n.image.is_none()), "wartet auf den Zeiger");
    p.frame(vec![egui::Event::PointerMoved(at)]);
    assert!(p.app.s.map.nodes[id].image.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Auch in den anderen Ansichten zählt, worüber losgelassen wird, nicht was ausgewählt ist.
#[test]
fn files_land_on_the_row_or_card_below() {
    let (_, files) = pictures("ansichten");
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm] {
        let mut p = Probe::new(0);
        let mut m = Map::new("Mitte");
        let col = m.add_child(m.root, "Offen");
        let ids: Vec<NodeId> = (0..3).map(|i| m.add_child(col, &format!("K{i}"))).collect();
        for &i in &ids {
            m.nodes[i].set_attr(crate::model::TASK_START, Some("2026-01-05"));
            m.nodes[i].set_attr(crate::model::TASK_END, Some("2026-01-09"));
        }
        p.app.s = Session::new(m);
        p.app.view = view;
        p.still();
        p.app.pick_topic(ids[0]);
        p.still();
        let spot = p.app.dropped.spots.iter().find(|s| s.0 == ids[1]).expect("die Zeile ist zu sehen").1;
        p.app.take_files(vec![files[0].clone()], Some(spot.center()));
        let v = view as u8;
        assert!(p.app.s.map.nodes[ids[1]].image.is_some() && p.app.s.map.nodes[ids[0]].image.is_none(), "{v}");
        assert_eq!(p.app.s.sel, ids[1], "{v}");
        p.still();
        let spot = p.app.dropped.spots.iter().find(|s| s.0 == ids[2]).unwrap().1;
        p.app.take_files(files.clone(), Some(spot.center()));
        assert_eq!(p.app.s.map.nodes[ids[2]].children.len(), files.len(), "{v}");
        assert!(p.app.topics_shown().contains(&p.app.s.sel), "{v}: ausgewählt ist, was man sieht");
    }
}
