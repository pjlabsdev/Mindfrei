//! Dateien aus Finder, Explorer und Dateimanager: Bilder auf Themen, Mindmaps öffnen, alles andere als
//! Anhang. Mehrere auf einmal bekommen je einen eigenen Unterpunkt.

use super::*;

#[cfg(target_os = "linux")]
pub(super) mod wayland;

const MAP_EXT: [&str; 13] = ["mm", "emmx", "xmind", "mmap", "itmz", "smmx", "mindnode", "mup", "km", "opml", "md", "markdown", "txt"];
/// So lange wird darauf gewartet, dass das System sagt, wo der Zeiger beim Loslassen war (Sekunden).
const WAIT: f64 = 0.3;

/// Losgelassene Dateien, deren Ziel noch nicht feststeht.
#[derive(Default)]
pub(super) struct Dropped {
    files: Vec<PathBuf>,
    since: f64,
    /// Zeilen und Karten der Gliederung, des Gantt-Diagramms und der Tafel im letzten Bild
    pub(super) spots: Vec<(NodeId, Rect)>,
}

/// Stelle des Zeigers in diesem Fenster. Beim Ziehen aus einem anderen Programm meldet das Fenster
/// selbst keine Bewegung, deshalb kommt sie vom System.
fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    // unter X11 kommt sie gleich nach dem Loslassen
    let moved = ctx.input(|i| i.events.iter().rev().find_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }));
    if moved.is_some() || cfg!(test) {
        return moved;
    }
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    system_pointer(ctx).map(|p| p - inner.min.to_vec2())
}

/// Zeiger auf dem Bildschirm in den Punkten von egui.
#[cfg(target_os = "macos")]
fn system_pointer(ctx: &egui::Context) -> Option<Pos2> {
    use objc2_app_kit::{NSEvent, NSScreen};
    let main = objc2::MainThreadMarker::new()?;
    // gezählt wird von der unteren linken Ecke des ersten Bildschirms
    let height = NSScreen::screens(main).iter().next()?.frame().size.height;
    let p = NSEvent::mouseLocation();
    Some(pos2(p.x as f32, (height - p.y) as f32) / ctx.zoom_factor())
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn system_pointer(ctx: &egui::Context) -> Option<Pos2> {
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: schreibt nur in die übergebene Stelle.
    let known = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } != 0;
    known.then(|| pos2(p.x as f32, p.y as f32) / ctx.pixels_per_point())
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_pointer(_: &egui::Context) -> Option<Pos2> {
    None
}

fn is_map(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| MAP_EXT.iter().any(|m| e.eq_ignore_ascii_case(m)))
}

impl Mindfrei {
    pub(super) fn handle_drops(&mut self, ctx: &egui::Context) {
        self.collect_drops(ctx);
        // die Ansicht trägt gleich ihre neuen ein
        self.dropped.spots.clear();
    }

    fn collect_drops(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "linux")]
        if let Some((files, at)) = wayland::take(ctx) {
            self.take_files(files, Some(at));
        }
        let (now, new) = ctx.input(|i| (i.time, i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>()));
        if !new.is_empty() {
            self.dropped.files.extend(new);
            self.dropped.since = now;
        }
        if self.dropped.files.is_empty() {
            return;
        }
        let at = pointer(ctx);
        if at.is_none() && now - self.dropped.since < WAIT {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
        }
        let files = std::mem::take(&mut self.dropped.files);
        self.take_files(files, at);
    }

    /// Nimmt Dateien an, die bei `at` losgelassen wurden: das Thema dort, sonst das ausgewählte.
    pub(super) fn take_files(&mut self, files: Vec<PathBuf>, at: Option<Pos2>) {
        let target = at.and_then(|p| {
            if self.view != View::Map {
                return self.dropped.spots.iter().rev().find(|s| s.1.contains(p)).map(|s| s.0);
            }
            let area = self.canvas_rect.filter(|a| a.contains(p))?;
            let w = (p - (area.center() + self.pan)) / self.zoom;
            self.last_layout.as_ref()?.hit(w.x, w.y)
        });
        // auf einem Thema wird auch eine Mindmap zum Anhang
        let (maps, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|p| target.is_none() && is_map(p));
        let id = target.unwrap_or(self.s.sel);
        // ein Design neben einem Thema gilt der Map
        let (looks, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|p| target.is_none() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(mindfrei_core::designs::EXT)));
        if !looks.is_empty() {
            self.import_designs(&looks);
        }
        match files.as_slice() {
            [] => {}
            [one] => self.attach(id, one),
            _ => self.add_files(id, &files),
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !maps.is_empty() {
            self.open_from_system(maps);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = maps;
    }

    /// Mehrere Dateien: je ein Unterpunkt von `id`.
    pub(super) fn add_files(&mut self, id: NodeId, files: &[PathBuf]) {
        let names: Vec<_> = files.iter().map(|p| p.to_string_lossy()).collect();
        let Some(v) = self.exec("node.addFiles", json!({"id": id, "files": names})) else { return };
        // Unterpunkte einer Karte oder Aufgabe stehen dort nicht für sich: Sie selbst bleibt ausgewählt
        let hidden = !matches!(self.view, View::Map | View::Outline) && !self.topics_shown().contains(&self.s.sel);
        self.pick_shown(if hidden { id } else { self.s.sel });
        self.status = crate::i18n::trn(v["ids"].as_array().map_or(0, Vec::len), "1 Datei hinzugefügt", "{} Dateien hinzugefügt");
        let failed: Vec<&str> = v["failed"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).collect();
        if !failed.is_empty() {
            self.failed(&crate::i18n::trf("Diese Bilder ließen sich nicht lesen: {}", &[&failed.join(", ")]));
        }
    }

    /// Eine Datei: das Bild des Themas oder ein Link darauf, der Text bleibt.
    fn attach(&mut self, id: NodeId, path: &std::path::Path) {
        let file = path.to_string_lossy();
        if mindfrei_core::more::is_image(path) {
            self.exec("node.image", json!({"id": id, "file": file}));
        } else {
            // Link und Klammersymbol sind eine Handlung: „Rückgängig“ nimmt beides zugleich zurück
            let mut steps = vec![("node.set", json!({"id": id, "link": file}))];
            if !self.s.map.nodes[id].icons.iter().any(|i| i == "attach") {
                steps.push(("node.icon", json!({"id": id, "icon": "attach"})));
            }
            if let Err(e) = self.s.execute_batch("Datei anhängen", &[], &steps) {
                self.failed(&e);
            }
        }
        self.pick_topic(id);
    }
}

#[cfg(test)]
mod tests;
