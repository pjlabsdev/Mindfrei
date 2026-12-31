//! Herausziehen (Mac): Ein Punkt, der weit aus dem Fenster gezogen wird, wird zum Bild seines
//! Zweigs, das sich im Finder, in Mail oder in anderen Programmen ablegen lässt; das zentrale Thema
//! nimmt die ganze Mindmap mit. Dicht am Rand läuft wie bisher die Fläche mit.

use super::*;

#[cfg(target_os = "macos")]
mod mac;

/// So weit (Punkte) muss der Zeiger das Fenster verlassen haben.
const FAR: f32 = 60.0;
/// Ordner für die gezogenen Bilder; aufgeräumt wird beim nächsten Ziehen.
const FOLDER: &str = "mindfrei-ziehen";

impl Mindfrei {
    /// In jedem Bild während des Ziehens.
    pub(super) fn drag_outside(&mut self, ctx: &egui::Context) {
        if self.drag_node.is_none() || !cfg!(any(target_os = "macos", test)) {
            return;
        }
        let Some(at) = ctx.input(|i| i.pointer.latest_pos().filter(|_| i.pointer.primary_down())) else { return };
        if ctx.content_rect().distance_to_pos(at) < FAR {
            return;
        }
        let topics = self.dragged();
        let topics = if topics.is_empty() { self.drag_node.into_iter().collect() } else { topics };
        // der Punkt selbst bleibt, wo er war
        self.abort_drag();
        match self.picture_file(&topics) {
            Ok(file) => self.hand_over(ctx, file),
            Err(e) => self.refuse(Some("Herausziehen"), &crate::i18n::tr_dyn(&e)),
        }
    }

    /// PNG der Zweige (mit dem zentralen Thema: der ganzen Seite) in einer eigenen Datei.
    fn picture_file(&mut self, topics: &[NodeId]) -> Result<PathBuf, String> {
        let whole = topics.contains(&self.s.map.root);
        let sel = mindfrei_core::export::Selection { branches: if whole { vec![] } else { topics.to_vec() }, ..Default::default() };
        let png = self.export_pages("png", &sel)?.into_iter().next().ok_or("Es gibt nichts zu exportieren")?;
        let name = match topics {
            [one] if !whole => inspector::sanitize(&self.s.map.nodes[*one].text),
            _ => self.doc_name(),
        };
        let dir = std::env::temp_dir().join(format!("{FOLDER}-{}", std::process::id()));
        // was vom letzten Mal dort liegt, ist längst abgelegt
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| mindfrei_core::disk::failed(&dir, &e))?;
        let file = dir.join(format!("{name}.png"));
        std::fs::write(&file, png).map_err(|e| mindfrei_core::disk::failed(&file, &e))?;
        Ok(file)
    }

    fn hand_over(&mut self, ctx: &egui::Context, file: PathBuf) {
        #[cfg(target_os = "macos")]
        if !cfg!(test) {
            if let Err(e) = mac::begin(&file) {
                return self.refuse(Some("Herausziehen"), crate::i18n::tr(e));
            }
            // das Loslassen bekommt das System, nicht das Fenster
            released(ctx);
        }
        self.dragged_out = Some(file);
        ctx.request_repaint();
    }
}

#[cfg(target_os = "macos")]
fn flag() -> egui::Id {
    egui::Id::unique("pj_drag_released")
}

#[cfg(target_os = "macos")]
fn released(ctx: &egui::Context) {
    let id = ctx.viewport_id();
    ctx.data_mut(|d| d.insert_temp(flag().with(id), true));
}

/// Vor dem nächsten Bild: die Maustaste auch für die Oberfläche loslassen.
pub(super) fn let_go(ctx: &egui::Context, raw: &mut egui::RawInput) {
    #[cfg(target_os = "macos")]
    if ctx.data_mut(|d| d.remove_temp::<bool>(flag().with(raw.viewport_id))).is_some() {
        let pos = ctx.input_for(raw.viewport_id, |i| i.pointer.latest_pos()).unwrap_or_default();
        raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        raw.events.push(egui::Event::PointerGone);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (ctx, raw);
}

#[cfg(test)]
mod tests {
    use super::super::buttons::Probe;
    use super::*;

    #[test]
    fn a_topic_far_outside_becomes_a_picture() {
        let mut p = Probe::new(0);
        p.still();
        p.frames(vec![], 4);
        let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
        let (x, y) = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
        let at = p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(x, y) * p.app.zoom;
        let steps = p.app.s.undo.len();
        let before = p.app.s.map.nodes[id].clone();
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        p.frames(vec![egui::Event::PointerMoved(at)], 1);
        p.frames(vec![button(at, true)], 1);
        p.frames(vec![egui::Event::PointerMoved(at + vec2(30.0, 0.0))], 1);
        assert!(p.app.drag_node.is_some());
        // knapp draußen läuft nur die Fläche mit
        p.frames(vec![egui::Event::PointerMoved(pos2(-20.0, at.y))], 1);
        assert!(p.app.drag_node.is_some() && p.app.dragged_out.is_none());
        p.frames(vec![egui::Event::PointerMoved(pos2(-90.0, at.y))], 1);
        let file = p.app.dragged_out.clone().expect("herausgezogen");
        assert!(p.app.drag_node.is_none());
        assert_eq!(p.app.s.map.nodes[id], before);
        assert_eq!(p.app.s.undo.len(), steps);
        assert_eq!(file.file_stem().unwrap().to_str(), Some(inspector::sanitize(&before.text).as_str()));
        assert!(std::fs::read(&file).unwrap().starts_with(b"\x89PNG"));
        p.frames(vec![button(pos2(-90.0, at.y), false)], 2);
        // das zentrale Thema nimmt die ganze Seite mit und heißt wie die Datei
        let root = p.app.s.map.root;
        let all = p.app.picture_file(&[root]).unwrap();
        assert_eq!(all.file_stem().unwrap().to_str(), Some(p.app.doc_name().as_str()));
        std::fs::remove_dir_all(all.parent().unwrap()).unwrap();
    }
}
