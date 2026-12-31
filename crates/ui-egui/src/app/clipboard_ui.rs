//! Kopieren und Einfügen in der Oberfläche: eigene Themen, Text und Bilder über die Zwischenablage
//! des Systems, dazu die Menüs „Kopieren als“ und „Einfügen als“.

use super::*;
use crate::app::{icons::Icon, syslook::icon_item};
use mindfrei_core::engine::Part;
use std::sync::Arc;

mod files;
mod rich;
#[cfg(test)]
pub(super) use files::{set_copied, Keys};
#[cfg(test)]
pub(super) use rich::{last_html, set_html};

/// Bilder, die auf eine Antwort der System-Zwischenablage gewartet wird (sonst zählt die eigene).
const WAIT_FRAMES: u8 = 3;
const EMPTY: &str = "Die Zwischenablage ist leer";

#[derive(Default)]
pub(super) struct ClipState {
    wait: Option<Wait>,
    /// Größe des zuletzt selbst kopierten Bilds: daran ist es beim Einfügen zu erkennen
    pub(super) image: Option<[usize; 2]>,
    /// HTML zum fremden Text, der gerade eingefügt wird: Darin stehen die Ebenen einer Liste
    pub(super) html: Option<String>,
    keys: files::Keys,
    /// Einfügen gedrückt, aber es kam weder Text noch Bild
    swallowed: bool,
}

/// Angeforderter Inhalt der System-Zwischenablage.
struct Wait {
    /// Einfügeart, wenn sie von der Einstellung abweicht
    how: Option<String>,
    /// nur den Text in den Dialog „Inhalte einfügen“ übernehmen
    dialog: bool,
    frames: u8,
}

/// Was die System-Zwischenablage liefert.
enum Pasted {
    Text(String),
    Image(Arc<egui::ColorImage>),
}

fn take_paste(ctx: &egui::Context) -> Option<Pasted> {
    ctx.input_mut(|i| {
        let mut out = None;
        i.events.retain(|e| match e {
            egui::Event::Paste(t) => {
                out = Some(Pasted::Text(t.clone()));
                false
            }
            egui::Event::PasteImage(img) => {
                out = Some(Pasted::Image(img.clone()));
                false
            }
            _ => true,
        });
        out
    })
}

impl Mindfrei {
    /// Kopiert die Auswahl. `what` wie bei `edit.copy`; `None` = wie eingestellt.
    pub(super) fn copy(&mut self, what: Option<&str>) {
        let what = what.unwrap_or(self.beh.copy_what.id()).to_string();
        self.copy_or_cut("edit.copy", json!({"what": what}));
    }

    pub(super) fn cut(&mut self) {
        if self.copy_or_cut("edit.cut", json!({})) {
            self.multi.clear();
        }
    }

    /// Ergebnis: ob es ging
    fn copy_or_cut(&mut self, cmd: &str, mut params: serde_json::Value) -> bool {
        self.commit_edit();
        if !self.multi.is_empty() {
            params["ids"] = json!(self.targets());
        }
        params["html"] = json!(true);
        let Some(v) = self.exec(cmd, params) else { return false };
        self.clip.image = None;
        self.status = if cmd == "edit.cut" { "Ausgeschnitten".into() } else { "Kopiert".into() };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(img) = v["image"].as_str().and_then(|k| self.load_pixels(k)) {
            self.clip.image = Some(img.resolution());
            self.last_copy.clear();
            if let Some(ctx) = &self.ctx {
                ctx.copy_image(img);
            }
            return true;
        }
        if let Some(t) = v["text"].as_str() {
            self.put_out(t, v["html"].as_str());
        }
        true
    }

    /// Text in die Zwischenablage des Systems, dazu dasselbe als HTML.
    pub(super) fn put_out(&mut self, t: &str, html: Option<&str>) {
        self.last_copy = t.to_string();
        if let Some(ctx) = &self.ctx {
            if rich::copy(ctx, t, html) && crate::devlog::on() {
                // egui weiß davon nichts, das Protokoll sieht sonst nur dessen Aufträge
                devmode::note_copied(self, t);
            }
        }
    }

    /// HTML zum Text eines anderen Programms, wenn dessen Aussehen mitkommen soll.
    pub(super) fn foreign_html(&self) -> Option<String> {
        rich::read().filter(|_| self.beh.paste_format)
    }

    /// Bildpunkte eines eingebetteten oder verknüpften Bilds (Cliparts und Webadressen: keine).
    #[cfg(not(target_arch = "wasm32"))]
    fn load_pixels(&self, key: &str) -> Option<egui::ColorImage> {
        let bytes = match crate::media::data_uri_bytes(key) {
            Some((b, _)) => b,
            None if key.starts_with("clip:") || key.contains("://") => return None,
            None => {
                let p = std::path::Path::new(key);
                let dir = self.s.path.as_deref().and_then(std::path::Path::parent);
                crate::media::upright(mindfrei_core::disk::read(dir.filter(|_| p.is_relative()).map_or_else(|| p.to_path_buf(), |d| d.join(p))).ok()?)
            }
        };
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
    }

    /// Einfügen über Menüband oder Menü: fragt die System-Zwischenablage ab; die Antwort kommt in
    /// einem der nächsten Bilder ([`Self::poll_paste`]).
    pub(super) fn request_paste(&mut self, how: Option<&str>) {
        self.commit_edit();
        self.ask_clipboard(how, false);
    }

    /// Text der Zwischenablage für den Dialog „Inhalte einfügen“ holen.
    pub(super) fn request_paste_text(&mut self) {
        self.ask_clipboard(None, true);
    }

    fn ask_clipboard(&mut self, how: Option<&str>, dialog: bool) {
        self.clip.wait = Some(Wait { how: how.map(String::from), dialog, frames: 0 });
        if let Some(ctx) = &self.ctx {
            // ein Textfeld mit Fokus nähme die Antwort sonst selbst an
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ctx.request_repaint();
        }
    }

    /// Antwort auf [`Self::request_paste`] abholen; bleibt sie aus, gilt die eigene Zwischenablage.
    pub(super) fn poll_paste(&mut self, ctx: &egui::Context) {
        self.clip.swallowed = self.clip.keys.swallowed(ctx);
        let Some(mut w) = self.clip.wait.take() else { return };
        let got = take_paste(ctx);
        if got.is_none() && w.frames < WAIT_FRAMES {
            w.frames += 1;
            self.clip.wait = Some(w);
            ctx.request_repaint();
            return;
        }
        if w.dialog {
            if let Some(Pasted::Text(t)) = got {
                self.fill_paste_dialog(&t);
            }
            return;
        }
        self.paste(got, w.how.as_deref());
    }

    /// Kopieren, Ausschneiden und Einfügen über die Tastatur.
    pub(super) fn clipboard_events(&mut self, ctx: &egui::Context) {
        let (mut copy, mut cut) = (false, false);
        // markierten Text eines Kommentars kopiert egui selbst
        let text = self.comment_text_marked(ctx);
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                if text && matches!(e, egui::Event::Copy) {
                    return true;
                }
                copy |= matches!(e, egui::Event::Copy);
                cut |= matches!(e, egui::Event::Cut);
                !matches!(e, egui::Event::Copy | egui::Event::Cut)
            });
        });
        if cut {
            self.cut();
        } else if copy {
            self.copy(None);
        }
        if let Some(p) = take_paste(ctx) {
            self.paste(Some(p), None);
        } else if std::mem::take(&mut self.clip.swallowed) {
            if let Some(files) = files::pictures(None) {
                self.paste_pictures(&files);
            }
        }
    }

    /// Einfügen: eigene Themen, wenn der Inhalt von uns stammt (behält Notizen und Farben), sonst
    /// fremden Text oder ein Bild, jeweils wie in den Einstellungen gewählt.
    fn paste(&mut self, p: Option<Pasted>, how: Option<&str>) {
        // in einer Tabelle kommt Text in die Zellen
        if self.cell_cursor().is_some() && !matches!(p, Some(Pasted::Image(_))) {
            let t = if let Some(Pasted::Text(t)) = p { t } else { self.last_copy.clone() };
            if t.is_empty() {
                self.refuse(gates::name_of("edit.paste"), EMPTY);
            } else {
                self.paste_cells(&t, how == Some("text"));
            }
            return;
        }
        self.commit_edit();
        let text = match &p {
            Some(Pasted::Text(t)) => Some(t.as_str()),
            _ => None,
        };
        if how != Some("text") && !matches!(p, Some(Pasted::Image(_))) {
            if let Some(files) = files::pictures(text) {
                return self.paste_pictures(&files);
            }
        }
        let own = self.s.clipboard.is_some()
            && match &p {
                None => true,
                Some(Pasted::Text(t)) => t.trim_end() == self.last_copy.trim_end(),
                Some(Pasted::Image(i)) => self.clip.image == Some(i.resolution()),
            };
        match p {
            _ if own => {
                let how = how.unwrap_or(self.beh.paste_own.id()).to_string();
                self.paste_own(&how);
            }
            Some(Pasted::Text(t)) => self.paste_text_as_set(t, how == Some("text")),
            Some(Pasted::Image(img)) => self.paste_image(&img),
            None => self.refuse(gates::name_of("edit.paste"), EMPTY),
        }
    }

    pub(super) fn paste_own(&mut self, how: &str) {
        let into = self.s.sel;
        if let Some(v) = self.insert_into_view("edit.paste", json!({"as": how})) {
            self.status = format!("{} eingefügt", v["inserted"]);
            self.center_on = Some(self.s.sel);
            self.note_paste(paste_button::What::Own, how, into);
        }
    }

    /// Ob fremder Text Zellen einer Tabelle sind; eine Liste mit Zeichen und Tabulator ist keine.
    pub(super) fn pasted_cells(&self, t: &str) -> bool {
        mindfrei_core::engine::is_table(t, self.clip.html.as_deref())
    }

    /// Fremder Text, wie in den Einstellungen gewählt; `plain`: „Nur Text“, ohne Links und Tabelle.
    fn paste_text_as_set(&mut self, t: String, plain: bool) {
        use behaviour::{PasteCells, PasteText};
        let links = self.beh.paste_links && !plain;
        self.clip.html = if plain { None } else { rich::read() };
        if !plain && self.pasted_cells(&t) {
            return match self.beh.paste_cells {
                PasteCells::Table => self.paste_foreign(t, "table", links),
                PasteCells::Outline => self.paste_foreign(t, "outline", links),
                PasteCells::Ask => self.paste_ask = Some(t),
            };
        }
        match self.beh.paste_text {
            PasteText::Ask if behaviour::several_lines(&t) => self.paste_ask = Some(t),
            PasteText::One => self.paste_foreign(t, "one", links),
            _ => self.paste_foreign(t, "outline", links),
        }
    }

    #[cfg(test)]
    pub(super) fn paste_text(&mut self, text: Option<String>) {
        self.paste(text.map(Pasted::Text), None);
    }

    /// Bild (z. B. ein Bildschirmfoto) in die Map übernehmen.
    fn paste_image(&mut self, img: &egui::ColorImage) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let rgba: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            let mut png = std::io::Cursor::new(Vec::new());
            let made = image::RgbaImage::from_raw(img.resolution()[0] as u32, img.resolution()[1] as u32, rgba)
                .ok_or_else(|| "Bild nicht lesbar".to_string())
                .and_then(|i| i.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string()))
                .and_then(|_| crate::media::embed_bytes(png.get_ref()));
            self.insert_image(made);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = img;
    }

    /// Bild (eingebettet oder als Datei) an den ausgewählten Punkt hängen, wie in den Einstellungen gewählt.
    pub(super) fn insert_image(&mut self, made: Result<String, String>) {
        match made {
            Ok(file) => {
                let child = self.beh.paste_image == behaviour::PasteImage::Child;
                if self.exec("edit.pasteImage", json!({"file": file, "child": child})).is_some() {
                    self.status = "Bild eingefügt".into();
                    self.go_to(self.s.sel);
                }
            }
            Err(e) => self.failed(&e),
        }
    }

    /// Einträge „Kopieren als“: nur Text, nur das Thema und jeder Inhalt, den das Thema hat.
    pub(super) fn copy_menu(&mut self, ui: &mut egui::Ui) {
        let mut run = None;
        for (label, what) in [("Thema mit Unterpunkten", "all"), ("Nur das Thema", "topic"), ("Nur Text", "text")] {
            if ui.button(crate::i18n::tr(label)).clicked() {
                run = Some(what);
            }
        }
        let n = &self.s.map.nodes[self.s.sel];
        let has: Vec<_> = Part::ALL.iter().filter(|p| self.multi.is_empty() && p.0.text(n).is_some()).collect();
        if !has.is_empty() {
            ui.separator();
        }
        for (_, what, label) in has {
            if ui.button(crate::i18n::tr(label)).clicked() {
                run = Some(what);
            }
        }
        if let Some(what) = run {
            self.copy(Some(what));
            ui.close();
        }
    }

    /// Einträge „Einfügen als“ wie die Einfügeoptionen in Word.
    pub(super) fn paste_menu(&mut self, ui: &mut egui::Ui) {
        for (icon, label, id) in [
            (Icon::Paste, "Alles beibehalten", "edit.paste.all"),
            (Icon::Brush, "Format des Ziels", "edit.paste.target"),
            (Icon::TextColor, "Nur Text", "edit.paste.text"),
            (Icon::MainBranch, "Ohne Unterpunkte", "edit.paste.topic"),
            (Icon::Compare, "Inhalte einfügen …", "edit.pasteSpecial"),
        ] {
            if icon_item(ui, icon, label, true).clicked() {
                self.run(id);
                ui.close();
            }
        }
    }
}
