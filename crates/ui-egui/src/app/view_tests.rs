//! Ein Befehl bewirkt in Gliederung, Gantt, Kanban und Brainstorming dasselbe wie in der Map,
//! oder ein Hinweis sagt, warum nicht.

use super::headless::app;
use super::smoke::{full, sample, SKIP};
use super::*;

const VIEWS: [&str; 4] = ["view.outline", "view.gantt", "view.kanban", "view.brainstorm"];

/// Die Datei ohne Kennungen und Zeiten, die das Speichern neu vergibt.
fn look(m: &Map) -> Vec<String> {
    let mut m = m.clone();
    // die Lage des Blatts hält erst die Map fest, wenn sie es zum ersten Mal zeigt
    m.style.page = m.style.page.map(|p| crate::page::PageSetup { pin: None, ..crate::page::PageSetup::decode(&p) }.encode());
    let xml = crate::mm::write(&m);
    xml.split('<').map(|t| t.split_inclusive(' ').filter(|a| !["ID=", "CREATED=", "MODIFIED=", "DESTINATION="].iter().any(|x| a.starts_with(x))).collect()).collect()
}

#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn commands_do_the_same_in_every_view() {
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design.", "shape."].iter().any(|p| id.starts_with(p));
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "track.", "view."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let check = |id: &str| {
        let run = |view: Option<&str>, sel: NodeId, multi: &[NodeId]| {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            if let Some(v) = view {
                app.run(v);
                full(&mut app, 1360.0);
            }
            app.s.sel = sel;
            app.multi = multi.iter().copied().collect();
            app.notice = None;
            let was = look(&app.s.map);
            app.run(id);
            full(&mut app, 1360.0);
            // Neues bekommt Text: Eine leere Karte verschwindet wieder, sobald man sie verlässt
            if let Some(e) = &mut app.board.edit {
                e.1.push_str("neu");
                app.finish_card(true);
            } else if let Some(e) = &mut app.edit {
                e.text.push_str("neu");
            }
            app.commit_edit();
            let now = look(&app.s.map);
            let diff: Vec<String> = now.iter().filter(|x| !was.contains(x)).chain(was.iter().filter(|x| !now.contains(x))).cloned().collect();
            let shown: Vec<NodeId> = match app.view {
                View::Gantt => app.gantt_rows().iter().map(|r| r.id).collect(),
                View::Kanban | View::Brainstorm => (0..app.s.map.nodes.len()).filter(|&i| app.on_board(i)).collect(),
                _ => (0..app.s.map.nodes.len()).collect(),
            };
            (now, diff, app.notice.as_ref().map(|n| n.why.clone()), (app.s.sel, shown))
        };
        let mut bad = Vec::new();
        for (sel, multi) in [(3, &[][..]), (1, &[2][..])] {
            let (map, _, _, (at, _)) = run(None, sel, multi);
            for v in VIEWS {
                // neue Vorgänge bekommen im Gantt gleich ein Datum
                if v == "view.gantt" && ["node.before", "node.child", "node.sibling"].contains(&id) {
                    continue;
                }
                let (here, diff, why, (sat, shown)) = run(Some(v), sel, multi);
                if here != map && why.is_none() {
                    let diff: Vec<String> = diff.iter().take(2).map(|t| t.chars().take(160).collect()).collect();
                    bad.push(format!("{id} an {sel}+{multi:?} in {v}: anders, hier {diff:?}"));
                // was die Ansicht nicht zeigt, kann dort auch nicht ausgewählt sein
                } else if here == map && at != sat && shown.contains(&at) {
                    bad.push(format!("{id} an {sel}+{multi:?} in {v}: danach {sat} statt {at} ausgewählt"));
                }
            }
        }
        bad
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().skip(w).step_by(workers).flat_map(|id| check(id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
