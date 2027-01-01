//! Seite Datei › Speichern unter nach dem Aufbau von Word: links die Orte, rechts Ordner,
//! Dateiname, Dateityp und Speichern, darunter der Inhalt des Ordners.

use super::*;
use crate::app::places::{self, Place};
use crate::app::syslook;
use crate::i18n::{tr, trf};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// So viele Einträge zeigt die Liste eines Ordners höchstens.
const MAX_ENTRIES: usize = 500;

/// Eintrag eines Ordners.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    name: String,
    dir: bool,
    /// zuletzt geändert, Sekunden seit 1970
    changed: Option<i64>,
}

type Listing = Result<Vec<Entry>, String>;

/// Zustand der Seite; gilt, solange sie offen ist.
#[derive(Default)]
pub struct SavePage {
    /// letztes Bild, in dem die Seite zu sehen war: danach beginnt sie von vorn
    seen: u64,
    places: Vec<Place>,
    /// Ordner der zuletzt geöffneten Mindmaps
    recent: Vec<PathBuf>,
    /// `None` = Liste der zuletzt verwendeten Ordner
    pub(in crate::app) folder: Option<PathBuf>,
    pub(in crate::app) name: String,
    pub(in crate::app) kind: Option<&'static str>,
    list: Option<Listing>,
    /// Lesen im Hintergrund: Netzlaufwerke dauern, und macOS fragt vorher um Erlaubnis
    reading: Option<Arc<Mutex<Option<Listing>>>>,
    /// Name eines neuen Ordners, solange er eingegeben wird
    new_folder: Option<String>,
    error: Option<String>,
}

impl SavePage {
    pub(in crate::app) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn open(&mut self, ctx: &egui::Context, folder: Option<PathBuf>) {
        (self.list, self.reading, self.new_folder, self.error) = (None, None, None, None);
        self.folder = folder;
        let Some(dir) = self.folder.clone() else { return };
        let slot = Arc::new(Mutex::new(None));
        let (to, wake) = (slot.clone(), crate::app::windows::waker(ctx));
        let work = std::thread::spawn(move || {
            let r = read(&dir);
            if let Ok(mut s) = to.lock() {
                *s = Some(r);
            }
            wake();
        });
        // Bilder und Klicktests sollen nicht vom Tempo des Rechners abhängen
        if cfg!(test) {
            let _ = work.join();
        }
        self.reading = Some(slot);
    }

    fn poll(&mut self) {
        let done = self.reading.as_ref().and_then(|s| s.lock().ok()?.take());
        if let Some(l) = done {
            self.list = Some(l);
            self.reading = None;
        }
    }
}

/// Ordner und Dateien, Ordner zuerst; Verstecktes bleibt weg.
fn read(dir: &Path) -> Listing {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map_err(|e| mindfrei_core::disk::failed(dir, &e))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = std::fs::metadata(e.path()).ok()?;
            let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok());
            (!name.starts_with(['.', '$']) && !hidden(&meta)).then_some(Entry { name, dir: meta.is_dir(), changed })
        })
        .collect();
    v.sort_by_cached_key(|e| (!e.dir, mindfrei_core::sorting::key(&e.name)));
    Ok(v)
}

#[cfg(windows)]
fn hidden(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    // versteckt (2) oder Systemdatei (4)
    m.file_attributes() & 6 != 0
}

#[cfg(not(windows))]
fn hidden(_: &std::fs::Metadata) -> bool {
    false
}

/// Warum ein Name nicht als Dateiname taugt; `None` = in Ordnung.
fn name_problem(name: &str) -> Option<&'static str> {
    let n = name.trim();
    let device = n.split('.').next().unwrap_or_default().trim().to_uppercase();
    let numbered = |p: &str| device.strip_prefix(p).is_some_and(|r| r.len() == 1 && r.as_bytes()[0].is_ascii_digit());
    if n.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) {
        Some("Diese Zeichen sind in Dateinamen nicht erlaubt: \\ / : * ? \" < > |")
    } else if matches!(n, "." | "..") || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") {
        Some("Diesen Namen verwendet das System selbst.")
    } else {
        None
    }
}

/// Zieldatei: Die Endung kommt aus dem Dateityp und steht nie doppelt da.
fn target(folder: &Path, name: &str, kind: &str) -> PathBuf {
    let name = name.trim();
    let end = format!(".{kind}");
    let cut = name.len().saturating_sub(end.len());
    let stem = match (name.get(..cut), name.get(cut..)) {
        (Some(s), Some(e)) if !s.is_empty() && e.eq_ignore_ascii_case(&end) => s,
        _ => name,
    };
    folder.join(format!("{stem}{end}"))
}

/// Dateitypen der Auswahlliste: zuerst die Mindmap selbst, dann alle Exportformate.
fn kinds() -> Vec<Vec<&'static str>> {
    let mut v = vec![vec!["mm", "pdf"]];
    v.extend(FILE_TYPES.iter().map(|g| g.1.iter().map(|t| t.0).filter(|k| *k != "mm").collect()));
    v.insert(2, IMAGE_TYPES.iter().map(|t| t.0).collect());
    v
}

/// Name eines Dateityps mit Endung für Auswahllisten und Dateifenster.
pub(in crate::app) fn type_name(kind: &str) -> String {
    match kind {
        "mm" => with_ext("mm", "Mindfrei-Mindmap"),
        "pdf" => with_ext("pdf", "PDF-Dokument"),
        _ => IMAGE_TYPES.iter().chain(FILE_TYPES.iter().flat_map(|g| g.1)).find(|t| t.0 == kind).map_or_else(|| kind.to_uppercase(), |t| with_ext(t.0, t.1)),
    }
}

pub(super) fn save_as_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    let pass = ui.ctx().cumulative_pass_nr();
    if app.save_page.seen == 0 || pass > app.save_page.seen + 1 {
        let mut p = SavePage { places: places::places(), name: app.doc_name(), ..Default::default() };
        for dir in app.recent.iter().chain(&app.favorites).filter_map(|f| Path::new(f).parent()) {
            if !p.recent.iter().any(|r| r == dir) && dir.is_dir() {
                p.recent.push(dir.into());
            }
        }
        p.open(ui.ctx(), app.save_dir());
        app.save_page = p;
    }
    app.save_page.seen = pass;
    app.save_page.poll();
    // für die Dauer des Bildes herausgenommen, damit Speichern auf die ganze App zugreifen kann
    let mut p = std::mem::take(&mut app.save_page);
    let narrow = ui.available_width() < 700.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(if narrow { 150.0 } else { 230.0 });
            ui.spacing_mut().item_spacing.y = 2.0;
            place_list(app, ui, k, &mut p, out);
        });
        let (line, _) = ui.allocate_exact_size(vec2(if narrow { 1.0 } else { 25.0 }, 420.0), Sense::hover());
        let right = ui.vertical(|ui| {
            ui.set_width(ui.available_width().clamp(260.0, 720.0));
            target_fields(app, ui, k, &mut p, out);
            ui.add_space(14.0);
            folder_list(ui, k, &mut p);
        });
        ui.painter().vline(line.center().x, line.top()..=line.bottom().max(right.response.rect.bottom()), Stroke::new(1.0, k.separator));
    });
    app.save_page = p;
}

fn place_item(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, on, label));
    let p = ui.painter();
    if on || resp.hovered() {
        p.rect_filled(r, 6.0, if on { k.pressed } else { k.hover });
    }
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), vec2(24.0, 24.0)), icon, k.text, k.accent);
    let mut job = egui::text::LayoutJob::simple_singleline(label.into(), FontId::proportional(14.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 60.0);
    let g = p.layout_job(job);
    p.galley(pos2(r.left() + 50.0, r.center().y - g.size().y / 2.0), g, k.text);
    resp.clicked()
}

fn place_list(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, p: &mut SavePage, out: &mut Out) {
    if place_item(ui, k, Icon::Recent, tr("Zuletzt verwendet"), p.folder.is_none()) {
        p.open(ui.ctx(), None);
    }
    for place in p.places.clone() {
        if place_item(ui, k, place.icon, crate::i18n::tr_dyn(&place.label).as_ref(), p.folder.as_ref() == Some(&place.dir)) {
            p.open(ui.ctx(), Some(place.dir));
        }
    }
    if place_item(ui, k, Icon::Open, tr("Durchsuchen …"), false) {
        browse(app, p, out);
    }
}

/// Das Dateifenster des Systems, mit dem Namen und Dateityp der Seite.
fn browse(app: &mut Mindfrei, p: &mut SavePage, out: &mut Out) {
    let kind = p.kind.unwrap_or("mm");
    let name = target(Path::new(""), if p.name.trim().is_empty() { "Mindmap" } else { &p.name }, kind);
    let dlg = native::FileDlg::new().add_filter(type_name(kind), &[kind]).set_directory(p.folder.clone().or_else(|| app.save_dir())).set_file_name(name.to_string_lossy());
    if let Some(path) = dlg.save_file() {
        write(app, p, kind, path, out);
    }
}

/// Was nicht ging, steht auf dieser Seite gleich neben dem Knopf; der Hinweis oben wäre doppelt.
fn explain(app: &mut Mindfrei, p: &mut SavePage) {
    p.error = Some(crate::i18n::tr_dyn(&app.status).to_string());
    app.notice = None;
}

/// Speichert die Mindmap oder schreibt eine Kopie im gewählten Dateityp.
fn write(app: &mut Mindfrei, p: &mut SavePage, kind: &'static str, path: PathBuf, out: &mut Out) {
    p.error = None;
    if !app.commit_document_edits() {
        return explain(app, p);
    }
    let saved = if kind == "mm" {
        app.save_file(path, true, 0)
    } else {
        match app.selection_for(kind).and_then(|sel| app.export_pages(kind, &sel)) {
            Ok(parts) => app.write_export(kind, &path, &parts),
            Err(e) => {
                app.failed(&format!("Export fehlgeschlagen: {e}"));
                false
            }
        }
    };
    if saved {
        out.close = true;
    } else {
        explain(app, p);
    }
}

fn save_here(app: &mut Mindfrei, p: &mut SavePage, out: &mut Out) {
    let Some(dir) = p.folder.clone() else { return };
    let kind = p.kind.unwrap_or("mm");
    let mut path = target(&dir, &p.name, kind);
    // Umlaute als ein oder zwei Zeichen: Die Datei der Liste ist gemeint, nicht eine zweite daneben
    let same = |a: &str| path.file_name().is_some_and(|n| mindfrei_core::model::composed(a) == mindfrei_core::model::composed(&n.to_string_lossy()));
    if let Some(e) = p.list.iter().flatten().flatten().find(|e| !e.dir && same(&e.name)) {
        path = dir.join(&e.name);
    }
    if kind == "mm" && app.s.path.as_ref() == Some(&path) {
        // dieselbe Datei: wie Speichern, samt der Frage nach fremden Änderungen
        if app.save(false) {
            out.close = true;
        } else {
            p.error = Some(crate::i18n::tr_dyn(&app.status).to_string());
        }
        return;
    }
    // bei Bildern mehrerer Seiten fragt der Export selbst nach den nummerierten Dateien
    if path.exists() && !native::confirm(tr("Speichern unter"), &trf("„{}“ gibt es in diesem Ordner schon. Ersetzen?", &[&path.file_name().unwrap_or_default().to_string_lossy()])) {
        return;
    }
    write(app, p, kind, path, out);
}

fn target_fields(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, p: &mut SavePage, out: &mut Out) {
    ui.spacing_mut().item_spacing.y = 8.0;
    let w = ui.available_width();
    // Ordner, mit einem Schritt nach oben
    ui.horizontal(|ui| {
        let up = p.folder.as_ref().and_then(|f| f.parent()).map(PathBuf::from);
        if crate::app::ribbon::small(ui, k, Icon::FolderUp, "", "Übergeordneter Ordner", false, gate(up.is_some(), "Darüber liegt kein weiterer Ordner")).clicked() {
            p.open(ui.ctx(), up);
        }
        let shown = p.folder.as_ref().map_or_else(|| tr("Ordner aus der Liste wählen").to_string(), |f| f.display().to_string());
        ui.add(egui::Label::new(RichText::new(&shown).size(13.5).color(k.text)).truncate().selectable(false)).tip(shown);
    });
    let edit = egui::TextEdit::singleline(&mut p.name).hint_text(tr("Dateinamen hier eingeben")).font(FontId::proportional(14.0)).margin(egui::Margin::symmetric(8, 6)).desired_width(w);
    let field = ui.add(edit);
    if out.fresh {
        // wie in Word gleich lostippen: der vorgeschlagene Name ist ausgewählt
        field.request_focus();
        let end = egui::text::CCursor::new(p.name.chars().count());
        crate::app::edit_menu::select(ui.ctx(), field.id, egui::text::CCursorRange::two(egui::text::CCursor::default(), end));
    }
    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let problem = name_problem(&p.name);
    let ready = gate(p.folder.is_some(), "Zuerst einen Ordner aus der Liste wählen").and(!p.name.trim().is_empty(), "Zuerst einen Dateinamen eingeben").and(problem.is_none(), problem.unwrap_or(""));
    let mut save = enter && ready.open();
    if enter && !save {
        syslook::refuse_key(ui.ctx(), "Speichern", &ready);
    }
    ui.horizontal(|ui| {
        let kind = p.kind.unwrap_or("mm");
        syslook::combo("pj_save_kind").width((w - 130.0).min(420.0)).selected_text(type_name(kind)).show_ui(ui, |ui| {
            for (i, group) in kinds().into_iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for x in group {
                    if ui.selectable_label(kind == x, type_name(x)).clicked() {
                        p.kind = Some(x);
                    }
                }
            }
        }).response.accessible_name(tr("Dateityp ändern"));
        let text = RichText::new(tr("Speichern")).color(Color32::WHITE);
        let button = egui::Button::new(text).fill(if ready.open() { k.accent } else { k.dim.gamma_multiply(0.5) }).min_size(vec2(100.0, 26.0));
        save |= ui.add_gated(ready, "Speichern", button).clicked();
    });
    if p.kind.is_some_and(|x| x != "mm") {
        ui.label(RichText::new(tr("Es entsteht eine Kopie in diesem Dateityp. Geöffnet bleibt die Mindmap.")).size(12.0).color(k.dim));
    }
    if let Some(e) = problem.map(tr).or(p.error.as_deref()) {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    ui.horizontal(|ui| {
        if ui.link(tr("Weitere Optionen …")).tip(tr("Öffnet das Dateifenster des Systems")).clicked() {
            browse(app, p, out);
        }
        ui.add_space(12.0);
        if p.folder.is_some() && p.new_folder.is_none() && ui.link(tr("Neuer Ordner")).clicked() {
            p.new_folder = Some(String::new());
        }
    });
    if save {
        save_here(app, p, out);
    }
}

/// Eingabe eines neuen Ordners; danach ist er gleich gewählt.
fn new_folder(ui: &mut Ui, k: &Tok, p: &mut SavePage) {
    let (Some(name), Some(dir)) = (p.new_folder.as_mut(), p.folder.clone()) else { return };
    let (mut make, mut cancel) = (false, false);
    // eigene Kennung: eine Meldung darüber darf das Feld nicht zu einem anderen machen
    let field = egui::Id::unique("pj_new_folder");
    syslook::field_row(ui, |ui| {
        icons::paint(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(4.0, 2.0), vec2(22.0, 22.0)), Icon::FolderNew, k.text, k.accent);
        ui.add_space(34.0);
        let r = ui.add(egui::TextEdit::singleline(name).id(field).hint_text(tr("Name des neuen Ordners")).desired_width(240.0));
        if name.is_empty() && !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        let problem = name_problem(name);
        let ok = gate(!name.trim().is_empty(), gates::NO_NAME).and(problem.is_none(), problem.unwrap_or(""));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        make = ui.button_if(ok.clone(), "Erstellen").clicked() || (enter && ok.open());
        if enter && !make {
            syslook::refuse_key(ui.ctx(), "Neuer Ordner", &ok);
        }
        // Esc gilt nur der Eingabe; verbraucht, sonst schlösse es den ganzen Datei-Bereich
        cancel = ui.button(tr("Abbrechen")).clicked() || (r.lost_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)));
    });
    ui.add_space(4.0);
    if make {
        let to = dir.join(name.trim());
        match std::fs::create_dir(&to) {
            Ok(()) => p.open(ui.ctx(), Some(to)),
            Err(e) => {
                p.error = Some(if e.kind() == std::io::ErrorKind::AlreadyExists { trf("„{}“ gibt es hier schon", &[&name.trim()]) } else { crate::i18n::tr_dyn(&mindfrei_core::disk::failed(&to, &e)).to_string() });
                // gleich weiterschreiben, um den Namen zu ändern
                ui.memory_mut(|m| m.request_focus(field));
            }
        }
    } else if cancel {
        p.new_folder = None;
    }
}

fn row(ui: &mut Ui, k: &Tok, name: &str, sub: &str, when: &str, ext: Option<&str>) -> bool {
    let h = if sub.is_empty() { 34.0 } else { 46.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, name));
    if !ui.is_rect_visible(r) {
        return resp.clicked();
    }
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, k.hover);
    }
    let at = pos2(r.left() + 20.0, r.center().y);
    match ext {
        None => icons::paint(p, Rect::from_center_size(at, vec2(22.0, 22.0)), Icon::Folder, k.text, k.accent),
        Some(e) => file_icon(p, Rect::from_center_size(at, vec2(18.0, 23.0)), e, k),
    }
    let line = |y: f32, t: &str, size: f32, c: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(t.into(), FontId::proportional(size), c);
        job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 48.0 - 130.0);
        let g = p.layout_job(job);
        p.galley(pos2(r.left() + 42.0, r.top() + y - g.size().y / 2.0), g, c);
    };
    if sub.is_empty() {
        line(h / 2.0, name, 13.5, k.text);
    } else {
        line(15.0, name, 13.5, k.text);
        line(32.0, sub, 11.5, k.dim);
    }
    p.text(pos2(r.right() - 122.0, r.center().y), Align2::LEFT_CENTER, when, FontId::proportional(12.5), k.dim);
    resp.clicked()
}

fn folder_list(ui: &mut Ui, k: &Tok, p: &mut SavePage) {
    ui.spacing_mut().item_spacing.y = 0.0;
    if p.folder.is_none() {
        section(ui, k, "Zuletzt verwendete Ordner");
        if p.recent.is_empty() {
            ui.label(RichText::new(tr("Noch keine Ordner verwendet.")).color(k.dim));
        }
        for dir in p.recent.clone() {
            let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| mindfrei_core::model::composed(&n.to_string_lossy()).into_owned());
            let parent = dir.parent().map(|d| d.display().to_string()).unwrap_or_default();
            if row(ui, k, &name, &parent, "", None) {
                p.open(ui.ctx(), Some(dir));
            }
        }
        return;
    }
    let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    for (x, t) in [(42.0, "Name"), (h.width() - 122.0, "Änderungsdatum")] {
        let g = ui.painter().layout_no_wrap(tr(t).into(), FontId::proportional(12.0), k.dim);
        // ein langes Wort rückt nach links statt aus dem Bild
        let x = x.min(h.width() - g.size().x - 4.0);
        ui.painter().galley(pos2(h.left() + x, h.center().y - g.size().y / 2.0), g, k.dim);
    }
    ui.painter().line_segment([h.left_bottom(), h.right_bottom()], Stroke::new(1.0, k.border));
    ui.add_space(4.0);
    new_folder(ui, k, p);
    let list = match &p.list {
        None => {
            ui.label(RichText::new(tr("Ordner wird gelesen …")).color(k.dim));
            return;
        }
        Some(Err(e)) => {
            ui.label(RichText::new(trf("Der Ordner lässt sich nicht lesen: {}", &[&crate::i18n::tr_dyn(e)])).color(k.dim));
            return;
        }
        Some(Ok(l)) => l,
    };
    // Ordner und nur Dateien vom gewählten Typ, wie im Dateifenster
    let kind = p.kind.unwrap_or("mm");
    let is_kind = |n: &str| Path::new(n).extension().is_some_and(|e| e.eq_ignore_ascii_case(kind));
    let mut shown: Vec<Entry> = list.iter().filter(|e| e.dir || is_kind(&e.name)).cloned().collect();
    let more = shown.len().saturating_sub(MAX_ENTRIES);
    shown.truncate(MAX_ENTRIES);
    if shown.is_empty() {
        ui.label(RichText::new(tr("Hier gibt es keine Ordner und keine Dateien dieses Typs.")).color(k.dim));
    }
    let now = chrono::Local::now().naive_local();
    for e in shown {
        let when = e.changed.map(|t| crate::app::recent::opened_at(t, now)).unwrap_or_default();
        if row(ui, k, &mindfrei_core::model::composed(&e.name), "", &when, (!e.dir).then_some(kind)) {
            if e.dir {
                p.open(ui.ctx(), p.folder.as_ref().map(|f| f.join(&e.name)));
            } else {
                // der Name der Datei; vor dem Ersetzen wird gefragt
                p.name = Path::new(&e.name).file_stem().map(|s| mindfrei_core::model::composed(&s.to_string_lossy()).into_owned()).unwrap_or_default();
            }
        }
    }
    if more > 0 {
        ui.add_space(6.0);
        ui.label(RichText::new(crate::i18n::trn(more, "1 weiterer Eintrag", "{} weitere Einträge")).color(k.dim));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_never_has_the_extension_twice() {
        let d = Path::new("x");
        for (name, kind, want) in [("Plan", "mm", "Plan.mm"), (" Plan.MM ", "mm", "Plan.mm"), ("Plan 1.2", "pdf", "Plan 1.2.pdf"), ("Plan.mm", "pdf", "Plan.mm.pdf"), (".mm", "mm", ".mm.mm"), ("ä", "mm", "ä.mm"), ("aä", "km", "aä.km")] {
            assert_eq!(target(d, name, kind), d.join(want), "{name}");
        }
    }

    #[test]
    fn bad_names_are_told() {
        for n in ["a/b", "a:b", "..", "nul", "COM1.x", "a\nb", "was?"] {
            assert!(name_problem(n).is_some(), "{n}");
        }
        for n in ["Plan 2027", "Büro – Übersicht", "Console", "COM10", ""] {
            assert!(name_problem(n).is_none(), "{n}");
        }
    }

    #[test]
    fn every_type_has_a_name_and_appears_once() {
        let all: Vec<&str> = kinds().into_iter().flatten().collect();
        assert_eq!(all.len(), 2 + IMAGE_TYPES.len() + FILE_TYPES.iter().map(|g| g.1.len()).sum::<usize>() - 1);
        for k in &all {
            assert_eq!(all.iter().filter(|x| *x == k).count(), 1, "{k}");
            assert!(type_name(k).ends_with(&format!("(.{k})")), "{}", type_name(k));
        }
    }
}
