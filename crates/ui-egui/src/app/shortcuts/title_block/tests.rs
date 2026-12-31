use super::super::super::buttons::Probe;
use super::*;

fn key(p: &mut Probe, key: Key) {
    p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
}

#[test]
fn keys_belong_to_the_field_that_was_clicked() {
    let mut p = Probe::new(0);
    p.app.exec("style.paper", json!({"titleBlock": {"on": true}}));
    p.app.run("view.fit");
    p.frames(vec![], 20);
    let map = |p: &Probe| (p.app.s.map.count(), p.app.s.map.preorder().iter().map(|&i| p.app.s.map.nodes[i].text.clone()).collect::<Vec<_>>());
    let before = map(&p);
    let (rect, field) = p.app.tb_cells[1];
    p.click(rect.center());
    p.frames(vec![], 4);
    assert_eq!(p.app.tb_sel, Some(field));
    let value = |p: &Probe, f: usize| p.app.page_setup().title_block.fields[f].1.clone();
    // lostippen ersetzt den Inhalt, auch das zweite Zeichen bleibt
    p.frames(vec![egui::Event::Text("A".into())], 3);
    p.frames(vec![egui::Event::Text("b".into())], 3);
    key(&mut p, Key::Enter);
    assert_eq!((value(&p, field).as_str(), p.app.tb_edit.is_none(), p.app.tb_sel), ("Ab", true, Some(field)));
    key(&mut p, Key::Delete);
    assert_eq!(value(&p, field), "");
    key(&mut p, Key::ArrowRight);
    let next = p.app.tb_sel.unwrap();
    assert_ne!(next, field);
    key(&mut p, Key::ArrowLeft);
    assert_eq!(p.app.tb_sel, Some(field));
    key(&mut p, Key::F2);
    assert!(p.app.tb_edit.is_some());
    key(&mut p, Key::Escape);
    assert_eq!(map(&p), before, "der ausgewählte Punkt bleibt unberührt");
}
