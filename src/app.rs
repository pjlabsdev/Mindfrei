//! Die PJmind-Oberfläche.

use crate::layout::{self, Dir, Layout, LayoutKind, Placed};
use crate::model::{Map, NodeId, Side};
use crate::theme::{self, parse_hex, to_hex, Theme};
use crate::engine::{self, Session};
use crate::export;
use serde_json::json;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Modifiers, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod backstage;
mod chrome;
mod icons;
mod keytips;
mod ribbon;
use ribbon::MARKERS;

const WRAP: [f32; 3] = [260.0, 230.0, 300.0];

#[cfg(target_os = "macos")]
const CMD: &str = "Cmd+";
#[cfg(not(target_os = "macos"))]
const CMD: &str = "Strg+";

/// Ersetzt ⌘/⇧ in Beschriftungen durch Text, den jede Schrift darstellen kann.
fn keys(s: &str) -> String {
    s.replace("⇧⌘", &format!("{CMD}Umschalt+")).replace('⌘', CMD).replace('↑', "Pfeil hoch").replace('↓', "Pfeil runter")
}

pub fn font_size(depth: usize) -> f32 {
    match depth {
        0 => 22.0,
        1 => 16.0,
        _ => 14.0,
    }
}

fn padding(depth: usize) -> Vec2 {
    match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ => vec2(6.0, 4.0),
    }
}

fn family(bold: bool) -> FontFamily {
    if bold {
        FontFamily::Name("bold".into())
    } else {
        FontFamily::Proportional
    }
}

/// Anschlusspunkte einer Kante (Weltkoordinaten).
pub fn edge_points(parent: &Placed, child: &Placed) -> ((f32, f32), (f32, f32)) {
    let pr = parent.rect;
    let cr = child.rect;
    let py = |p: &Placed| if p.depth >= 2 { p.rect.bottom() } else { p.rect.center().1 };
    match child.dir {
        Dir::Right => ((pr.right(), py(parent)), (cr.x, py(child))),
        Dir::Left => ((pr.x, py(parent)), (cr.right(), py(child))),
        Dir::Down => ((pr.center().0, pr.bottom()), (cr.center().0, cr.y)),
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    theme: usize,
    layout: Option<LayoutKind>,
    recent: Vec<String>,
    last_file: Option<String>,
    #[serde(default)]
    ribbon_collapsed: bool,
    #[serde(default)]
    autosave: bool,
    #[serde(default)]
    last_light: usize,
}

struct Edit {
    id: NodeId,
    text: String,
    focus: bool,
    created: bool,
}

#[derive(PartialEq)]
enum Pending {
    None,
    New,
    Open,
    OpenPath(String),
    Close,
    Template(usize),
}

pub struct PjMind {
    s: Session,
    last_copy: String,
    keytips: keytips::KeyTips,
    pending_copy: Option<String>,
    edit: Option<Edit>,
    pan: Vec2,
    zoom: f32,
    fit_next: bool,
    center_on: Option<NodeId>,
    layout_kind: LayoutKind,
    themes: Vec<Theme>,
    theme: usize,
    search: String,
    hits: Vec<NodeId>,
    hit_pos: usize,
    focus_search: bool,
    drag_node: Option<NodeId>,
    drag_pos: Option<Pos2>,
    show_panel: bool,
    status: String,
    recent: Vec<String>,
    pending: Pending,
    confirm: bool,
    allow_close: bool,
    panel_snapshot: bool,
    last_layout: Option<Layout>,
    ribbon_tab: usize,
    ribbon_collapsed: bool,
    focus_note: bool,
    focus_link: bool,
    show_help: bool,
    show_about: bool,
    backstage: Option<backstage::Page>,
    autosave: bool,
    palette: Option<String>,
    style_dirty: bool,
    last_title: String,
    last_light: usize,
    lines_cache: std::collections::HashMap<(String, u32, bool, u32), Vec<String>>,
}

impl PjMind {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let themes = theme::themes();
        let mut app = Self {
            s: Session::new(welcome_map()),
            last_copy: String::new(),
            keytips: Default::default(),
            pending_copy: None,
            edit: None,
            pan: Vec2::ZERO,
            zoom: 1.0,
            fit_next: true,
            center_on: None,
            layout_kind: settings.layout.unwrap_or(LayoutKind::Mindmap),
            theme: settings.theme.min(themes.len() - 1),
            themes,
            search: String::new(),
            hits: Vec::new(),
            hit_pos: 0,
            focus_search: false,
            drag_node: None,
            drag_pos: None,
            show_panel: true,
            status: "Willkommen bei PJmind".into(),
            recent: settings.recent,
            pending: Pending::None,
            confirm: false,
            allow_close: false,
            panel_snapshot: false,
            last_layout: None,
            ribbon_tab: 0,
            ribbon_collapsed: settings.ribbon_collapsed,
            focus_note: false,
            focus_link: false,
            show_help: false,
            show_about: false,
            backstage: None,
            autosave: settings.autosave,
            palette: None,
            style_dirty: false,
            last_title: String::new(),
            last_light: settings.last_light,
            lines_cache: Default::default(),
        };
        let arg = std::env::args().nth(1).filter(|a| a.ends_with(".mm"));
        if let Some(p) = arg.or(settings.last_file) {
            app.load(PathBuf::from(p));
        }
        app.apply_style(&cc.egui_ctx);
        app
    }

    fn theme(&self) -> &Theme {
        &self.themes[self.theme]
    }

    fn apply_style(&self, ctx: &egui::Context) {
        // Farben der Oberfläche wie in GridCraft (theme.rs, MIT/Apache-2.0)
        let k = ribbon::Tok::of(self.theme());
        let mut v = if k.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = k.window;
        v.window_fill = k.menu_bg;
        v.window_stroke = Stroke::new(1.0, k.border);
        v.extreme_bg_color = k.input_bg;
        v.faint_bg_color = k.window;
        v.override_text_color = Some(k.text);
        v.selection.bg_fill = k.accent_soft;
        v.selection.stroke = Stroke::new(1.0, k.accent);
        v.hyperlink_color = k.accent;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, k.separator);
        v.widgets.inactive.weak_bg_fill = k.card;
        v.widgets.inactive.bg_fill = k.card;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.hovered.weak_bg_fill = k.hover;
        v.widgets.hovered.bg_fill = k.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.active.weak_bg_fill = k.pressed;
        v.widgets.active.bg_fill = k.pressed;
        v.widgets.open.weak_bg_fill = k.pressed;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
        }
        v.menu_corner_radius = CornerRadius::same(6);
        v.window_corner_radius = CornerRadius::same(8);
        ctx.set_visuals(v);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.menu_margin = egui::Margin::same(6);
        });
    }

    fn title_text(&self) -> String {
        self.s.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{}.mm", sanitize(&self.s.map.nodes[self.s.map.root].text)))
    }

    /// Führt einen Befehl über seinen Namen aus (Befehlssuche, Menüs).
    fn run(&mut self, id: &str) {
        match id {
            "node.child" => self.add_child(),
            "node.sibling" => self.add_sibling(),
            "node.main" => {
                self.commit_edit();
                self.s.sel = self.s.map.root;
                self.add_child();
            }
            "node.edit" => self.start_edit(self.s.sel, false, None),
            "node.delete" => self.delete_selected(),
            "node.up" | "node.down" => {
                self.exec(if id == "node.up" { "node.moveUp" } else { "node.moveDown" }, json!({}));
            }
            "node.fold" => self.toggle_fold(self.s.sel),
            "node.bold" => {
                self.exec("format.bold", json!({}));
            }
            "edit.copy" | "edit.cut" | "edit.duplicate" | "edit.paste" => {
                self.commit_edit();
                if id == "edit.paste" {
                    self.paste_text(None);
                } else if let Some(v) = self.exec(id, json!({})) {
                    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                        self.last_copy = t.to_string();
                        self.pending_copy = Some(t.to_string());
                    }
                }
            }
            "node.note" => {
                self.show_panel = true;
                self.focus_note = true;
            }
            "node.link" => {
                self.show_panel = true;
                self.focus_link = true;
            }
            "edit.undo" => self.undo(),
            "edit.redo" => self.redo(),
            "layout.mindmap" | "layout.logic" | "layout.org" => {
                self.layout_kind = match id {
                    "layout.mindmap" => LayoutKind::Mindmap,
                    "layout.logic" => LayoutKind::Logic,
                    _ => LayoutKind::OrgChart,
                };
                self.fit_next = true;
            }
            "view.darkMode" => {
                if self.themes[self.theme].dark {
                    self.theme = self.last_light.min(self.themes.len() - 1);
                    if self.themes[self.theme].dark {
                        self.theme = 0;
                    }
                } else {
                    self.last_light = self.theme;
                    self.theme = self.themes.iter().position(|t| t.dark).unwrap_or(0);
                }
                self.style_dirty = true;
            }
            "view.fit" => self.fit_next = true,
            "view.zoomIn" => self.zoom = (self.zoom * 1.2).min(4.0),
            "view.zoomOut" => self.zoom = (self.zoom / 1.2).max(0.15),
            "view.zoom100" => {
                self.zoom = 1.0;
                self.center_on = Some(self.s.sel);
            }
            "view.collapseAll" => self.set_fold_all(true),
            "view.expandAll" => self.set_fold_all(false),
            "view.panel" => self.show_panel = !self.show_panel,
            "view.ribbon" => self.ribbon_collapsed = !self.ribbon_collapsed,
            "find" => self.focus_search = true,
            "find.next" => self.next_hit(),
            "file.new" => self.request(Pending::Template(0)),
            "file.open" => self.request(Pending::Open),
            "file.save" => {
                self.save(false);
            }
            "file.saveAs" => {
                self.save(true);
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.md" => self.export("md"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.opml" => self.export("opml"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.svg" => self.export("svg"),
            "file.autosave" => self.autosave = !self.autosave,
            "file.backstage" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Home);
            }
            "help.keys" => self.show_help = true,
            "help.about" => self.show_about = true,
            other => {
                if let Some(i) = other.strip_prefix("theme.").and_then(|n| n.parse::<usize>().ok()) {
                    if i < self.themes.len() {
                        self.theme = i;
                        self.style_dirty = true;
                    }
                }
            }
        }
    }

    // ---------- Dateien ----------

    fn load(&mut self, path: PathBuf) {
        match Session::open(&path) {
            Ok(sess) => {
                self.s = sess;
                self.after_document_change();
                self.status = format!("Geöffnet: {} ({} Punkte)", path.display(), self.s.map.count());
                self.remember(&path);
            }
            Err(e) => self.status = format!("Konnte die Datei nicht öffnen: {e}"),
        }
    }

    fn after_document_change(&mut self) {
        self.fit_next = true;
        self.edit = None;
        self.run_search();
    }

    fn remember(&mut self, path: &std::path::Path) {
        let s = path.to_string_lossy().to_string();
        self.recent.retain(|r| r != &s);
        self.recent.insert(0, s);
        self.recent.truncate(8);
    }

    /// Führt einen Engine-Befehl aus und zeigt Fehler in der Statusleiste.
    fn exec(&mut self, id: &str, params: serde_json::Value) -> Option<serde_json::Value> {
        match self.s.execute(id, params) {
            Ok(v) => {
                self.handle_requests();
                self.run_search();
                Some(v)
            }
            Err(e) => {
                self.status = e;
                None
            }
        }
    }

    fn handle_requests(&mut self) {
        for r in std::mem::take(&mut self.s.ui_requests) {
            match r {
                engine::UiRequest::Dialog("open") => self.do_pending(Pending::Open),
                engine::UiRequest::Dialog(_) => {
                    self.save(true);
                }
                engine::UiRequest::Edit(id) => self.start_edit(id, false, None),
            }
        }
    }

    fn save(&mut self, as_new: bool) -> bool {
        self.commit_edit();
        let path = if as_new || self.s.path.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut d = rfd::FileDialog::new().add_filter("Mindmap (Freeplane/FreeMind)", &["mm"]);
                d = d.set_file_name(format!("{}.mm", sanitize(&self.s.map.nodes[self.s.map.root].text)));
                d.save_file()
            }
            #[cfg(target_arch = "wasm32")]
            {
                None
            }
        } else {
            self.s.path.clone()
        };
        let Some(mut path) = path else { return false };
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        match self.s.save_to(path.clone()) {
            Ok(()) => {
                self.status = format!("Gespeichert: {}", path.display());
                self.remember(&path);
                true
            }
            Err(e) => {
                self.status = format!("Speichern fehlgeschlagen: {e}");
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export(&mut self, kind: &str) {
        self.commit_edit();
        let base = sanitize(&self.s.map.nodes[self.s.map.root].text);
        let (ext, content) = match kind {
            "md" => ("md", export::markdown(&self.s.map)),
            "opml" => ("opml", export::opml(&self.s.map)),
            _ => {
                let Some(svg) = self.svg_string() else { return };
                ("svg", svg)
            }
        };
        if let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("{base}.{ext}")).save_file() {
            match std::fs::write(&p, content) {
                Ok(()) => self.status = format!("Exportiert: {}", p.display()),
                Err(e) => self.status = format!("Export fehlgeschlagen: {e}"),
            }
        }
    }

    fn svg_string(&mut self) -> Option<String> {
        let layout = self.last_layout.as_ref()?;
        let theme = self.theme().clone();
        let map = &self.s.map;
        let branch = |id: NodeId| branch_color(map, &theme, id);
        let cache = &self.lines_cache;
        let lines = |id: NodeId| {
            let n = &map.nodes[id];
            let d = map.depth(id);
            let key = (n.text.clone(), font_size(d) as u32, d <= 1 || n.bold, WRAP[d.min(2)] as u32);
            cache.get(&key).cloned().unwrap_or_else(|| vec![n.text.clone()])
        };
        Some(export::svg(map, layout, &theme, &branch, &lines, &font_size))
    }

    // ---------- Bearbeiten ----------

    fn undo(&mut self) {
        self.commit_edit();
        if self.exec("edit.undo", json!({})).is_some() {
            self.status = "Rückgängig".into();
        }
    }

    fn redo(&mut self) {
        self.commit_edit();
        if self.exec("edit.redo", json!({})).is_some() {
            self.status = "Wiederholt".into();
        }
    }


    fn start_edit(&mut self, id: NodeId, created: bool, initial: Option<String>) {
        self.commit_edit();
        let text = initial.unwrap_or_else(|| self.s.map.nodes[id].text.clone());
        self.s.sel = id;
        self.edit = Some(Edit { id, text, focus: true, created });
        self.center_on = Some(id);
    }

    fn commit_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            let new = e.text.trim_end().to_string();
            if new != self.s.map.nodes[e.id].text {
                if !e.created {
                    self.s.checkpoint("Text ändern");
                }
                self.s.map.nodes[e.id].text = new;
                self.s.dirty = true;
                self.run_search();
            }
        }
    }

    fn cancel_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            if e.created && self.s.map.nodes[e.id].text.is_empty() {
                // neu angelegt und nichts eingegeben: wieder weg
                if let Some(next) = self.s.map.remove(e.id) {
                    self.s.sel = next;
                }
                self.s.undo.pop();
            }
        }
    }

    fn add_child(&mut self) {
        self.commit_edit();
        if let Some(v) = self.exec("node.addChild", json!({})) {
            let id = v["id"].as_u64().unwrap_or(0) as usize;
            self.start_edit(id, true, None);
        }
    }

    fn add_sibling(&mut self) {
        self.commit_edit();
        if let Some(v) = self.exec("node.addSibling", json!({})) {
            let id = v["id"].as_u64().unwrap_or(0) as usize;
            self.start_edit(id, true, None);
        }
    }

    fn clipboard(&mut self, id: &str, ctx: &egui::Context) {
        self.commit_edit();
        if let Some(v) = self.exec(id, json!({})) {
            if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                self.last_copy = t.to_string();
                ctx.copy_text(t.to_string());
                self.status = if id == "edit.cut" { "Ausgeschnitten".into() } else { "Kopiert".into() };
            }
        }
    }

    /// Einfügen: eigene Zwischenablage, wenn der Text von uns stammt (behält Notizen und Farben),
    /// sonst Text als Gliederung.
    fn paste_text(&mut self, text: Option<String>) {
        self.commit_edit();
        let params = match text {
            Some(t) if t != self.last_copy || self.s.clipboard.is_none() => json!({"text": t}),
            _ => json!({}),
        };
        if let Some(v) = self.exec("edit.paste", params) {
            self.status = format!("{} eingefügt", v["inserted"]);
        }
    }

    fn delete_selected(&mut self) {
        self.commit_edit();
        self.exec("node.delete", json!({}));
    }

    fn toggle_fold(&mut self, id: NodeId) {
        if self.s.map.nodes[id].children.is_empty() || id == self.s.map.root {
            return;
        }
        self.s.sel = id;
        self.exec("node.toggleFold", json!({"id": id}));
    }

    fn set_fold_all(&mut self, folded: bool) {
        self.commit_edit();
        self.exec(if folded { "view.collapseAll" } else { "view.expandAll" }, json!({}));
        self.fit_next = true;
    }

    fn reveal(&mut self, id: NodeId) {
        let mut p = self.s.map.nodes[id].parent;
        while let Some(x) = p {
            self.s.map.nodes[x].folded = false;
            p = self.s.map.nodes[x].parent;
        }
    }

    fn run_search(&mut self) {
        self.hits = self.s.map.find(&self.search);
        self.hit_pos = 0;
    }

    fn next_hit(&mut self) {
        if self.hits.is_empty() {
            return;
        }
        let id = self.hits[self.hit_pos % self.hits.len()];
        self.hit_pos = (self.hit_pos + 1) % self.hits.len();
        self.reveal(id);
        self.s.sel = id;
        self.center_on = Some(id);
    }

    fn navigate(&mut self, key: Key) {
        let Some(layout) = &self.last_layout else { return };
        let id = self.s.sel;
        let map = &self.s.map;
        let Some(p) = layout.get(id) else { return };
        let dir = if id == map.root { None } else { Some(p.dir) };
        let kids: Vec<NodeId> = if map.nodes[id].folded { vec![] } else { map.nodes[id].children.clone() };
        let first_kid_on = |side: Side| {
            kids.iter().copied().find(|&k| id != map.root || self.layout_kind != LayoutKind::Mindmap || map.nodes[k].side == side)
        };
        let parent = map.nodes[id].parent;
        let sib = |delta: i32| -> Option<NodeId> {
            let par = parent?;
            let ch = &map.nodes[par].children;
            let pos = ch.iter().position(|&c| c == id)? as i32 + delta;
            if pos < 0 || pos >= ch.len() as i32 {
                return None;
            }
            Some(ch[pos as usize])
        };
        let target = match (key, dir) {
            (Key::ArrowRight, None) => first_kid_on(Side::Right),
            (Key::ArrowLeft, None) => first_kid_on(Side::Left),
            (Key::ArrowDown, None) if self.layout_kind == LayoutKind::OrgChart => first_kid_on(Side::Right),
            (Key::ArrowRight, Some(Dir::Right)) | (Key::ArrowLeft, Some(Dir::Left)) | (Key::ArrowDown, Some(Dir::Down)) => {
                kids.first().copied()
            }
            (Key::ArrowLeft, Some(Dir::Right)) | (Key::ArrowRight, Some(Dir::Left)) | (Key::ArrowUp, Some(Dir::Down)) => parent,
            (Key::ArrowUp, Some(Dir::Left | Dir::Right)) | (Key::ArrowLeft, Some(Dir::Down)) => sib(-1),
            (Key::ArrowDown, Some(Dir::Left | Dir::Right)) | (Key::ArrowRight, Some(Dir::Down)) => sib(1),
            _ => None,
        };
        if let Some(t) = target {
            self.s.sel = t;
            self.center_on = Some(t);
        }
    }

    fn request(&mut self, p: Pending) {
        self.commit_edit();
        if self.s.dirty {
            self.pending = p;
            self.confirm = true;
        } else {
            self.do_pending(p);
        }
    }

    fn do_pending(&mut self, p: Pending) {
        match p {
            Pending::New => {
                let _ = self.s.execute("file.new", json!({}));
                self.after_document_change();
                self.start_edit(0, false, None);
            }
            Pending::Open => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Mindmap (Freeplane/FreeMind)", &["mm"]).pick_file() {
                    self.load(p);
                }
            }
            Pending::OpenPath(p) => self.load(PathBuf::from(p)),
            Pending::Template(i) => {
                let _ = self.s.execute("file.new", json!({"template": i}));
                self.after_document_change();
                self.status = "Neue Mindmap".into();
            }
            Pending::Close => {
                self.allow_close = true;
            }
            Pending::None => {}
        }
    }

    // ---------- Tastatur ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let consume = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        if consume(shift_cmd, Key::Z) {
            self.redo();
        }
        if consume(cmd, Key::Z) {
            self.undo();
        }
        if consume(cmd, Key::Y) {
            self.redo();
        }
        if consume(shift_cmd, Key::S) {
            self.save(true);
        }
        if consume(cmd, Key::S) {
            self.save(false);
        }
        if consume(cmd, Key::O) {
            self.request(Pending::Open);
        }
        if consume(cmd, Key::N) {
            self.request(Pending::New);
        }
        if consume(cmd, Key::F) {
            self.focus_search = true;
        }
        if let Some(t) = self.pending_copy.take() {
            ctx.copy_text(t);
        }
        if consume(cmd, Key::Num0) {
            self.fit_next = true;
        }
        if consume(cmd, Key::Equals) || consume(cmd, Key::Plus) {
            self.zoom = (self.zoom * 1.2).min(4.0);
        }
        if consume(cmd, Key::Minus) {
            self.zoom = (self.zoom / 1.2).max(0.15);
        }

        let text_focus = ctx.memory(|m| m.focused().is_some());
        if self.edit.is_some() || text_focus {
            return;
        }
        // Zwischenablage: egui liefert Kopieren/Ausschneiden/Einfügen als eigene Ereignisse
        let clip = ctx.input_mut(|i| {
            let mut out = None;
            i.events.retain(|e| match e {
                egui::Event::Copy => {
                    out = Some(("edit.copy", None));
                    false
                }
                egui::Event::Cut => {
                    out = Some(("edit.cut", None));
                    false
                }
                egui::Event::Paste(t) => {
                    out = Some(("edit.paste", Some(t.clone())));
                    false
                }
                _ => true,
            });
            out
        });
        match clip {
            Some(("edit.paste", t)) => self.paste_text(t),
            Some((id, _)) => self.clipboard(id, ctx),
            None => {}
        }
        if consume(cmd, Key::D) {
            self.exec("edit.duplicate", json!({}));
        }
        if consume(cmd, Key::B) {
            self.exec("format.bold", json!({}));
        }
        if consume(cmd, Key::ArrowUp) {
            self.exec("node.moveUp", json!({}));
        }
        if consume(cmd, Key::ArrowDown) {
            self.exec("node.moveDown", json!({}));
        }
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            if consume(Modifiers::NONE, k) {
                self.navigate(k);
            }
        }
        if consume(Modifiers::NONE, Key::Tab) || consume(Modifiers::NONE, Key::Insert) {
            self.add_child();
        } else if consume(Modifiers::NONE, Key::Enter) {
            self.add_sibling();
        } else if consume(Modifiers::NONE, Key::F2) {
            self.start_edit(self.s.sel, false, None);
        } else if consume(Modifiers::NONE, Key::Delete) || consume(Modifiers::NONE, Key::Backspace) {
            self.delete_selected();
        } else if consume(Modifiers::NONE, Key::Space) {
            self.toggle_fold(self.s.sel);
        } else if consume(Modifiers::NONE, Key::Escape) {
            self.search.clear();
            self.run_search();
        } else {
            // Direkt lostippen ersetzt den Text des gewählten Knotens
            let typed = ctx.input_mut(|i| {
                let mut t = None;
                i.events.retain(|e| match e {
                    egui::Event::Text(s) if t.is_none() && !s.trim().is_empty() && !(i.modifiers.alt && !i.modifiers.ctrl) => {
                        t = Some(s.clone());
                        false
                    }
                    _ => true,
                });
                t
            });
            if let Some(t) = typed {
                self.s.checkpoint("Änderung");
                self.start_edit(self.s.sel, true, Some(t));
            }
        }
    }

    // ---------- Oberfläche ----------

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let id = self.s.sel;
        let depth = self.s.map.depth(id);
        ui.add_space(6.0);
        ui.heading("Eigenschaften");
        ui.add_space(4.0);

        let snap = |s: &mut Self, resp: &egui::Response| {
            if resp.gained_focus() && !s.panel_snapshot {
                s.s.checkpoint("Eigenschaften");
                s.panel_snapshot = true;
            }
            if resp.lost_focus() {
                s.panel_snapshot = false;
            }
            if resp.changed() {
                s.s.dirty = true;
            }
        };

        ui.label("Text");
        let mut text = self.s.map.nodes[id].text.clone();
        let r = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
        snap(self, &r);
        if r.changed() {
            self.s.map.nodes[id].text = text;
            self.run_search();
        }

        ui.add_space(4.0);
        ui.label("Notiz");
        let mut note = self.s.map.nodes[id].note.clone();
        let r = ui.add(
            egui::TextEdit::multiline(&mut note)
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .hint_text("Details, Quellen, Gedanken …"),
        );
        if self.focus_note {
            r.request_focus();
            self.focus_note = false;
        }
        snap(self, &r);
        if r.changed() {
            self.s.map.nodes[id].note = note;
        }

        ui.add_space(4.0);
        ui.label("Link");
        let mut link = self.s.map.nodes[id].link.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut link).hint_text("https://…").desired_width(f32::INFINITY));
        if self.focus_link {
            r.request_focus();
            self.focus_link = false;
        }
        snap(self, &r);
        if r.changed() {
            self.s.map.nodes[id].link = if link.trim().is_empty() { None } else { Some(link) };
        }
        if let Some(l) = self.s.map.nodes[id].link.clone() {
            ui.hyperlink_to("Link öffnen ↗", l);
        }

        ui.add_space(8.0);
        ui.separator();
        if depth >= 2 {
            ui.label("Markierung");
            ui.horizontal_wrapped(|ui| {
                for (name, col) in MARKERS {
                    let c = col.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
                    let current = self.s.map.nodes[id].background.as_deref() == col;
                    if swatch(ui, c, current, name).clicked() {
                        self.s.checkpoint("Änderung");
                        self.s.map.nodes[id].background = col.map(String::from);
                    }
                }
            });
            let mut bold = self.s.map.nodes[id].bold;
            if ui.checkbox(&mut bold, "Fett").changed() {
                self.s.checkpoint("Änderung");
                self.s.map.nodes[id].bold = bold;
            }
        }
        if depth >= 1 {
            let branch = self.s.map.branch_of(id).unwrap_or(id);
            ui.label("Astfarbe");
            ui.horizontal_wrapped(|ui| {
                let palette = self.theme().branches.clone();
                if swatch(ui, Color32::TRANSPARENT, self.s.map.nodes[branch].color.is_none(), "automatisch").clicked() {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[branch].color = None;
                }
                for c in palette {
                    let hex = to_hex(c);
                    let current = self.s.map.nodes[branch].color.as_deref().map(|s| s.eq_ignore_ascii_case(&hex)).unwrap_or(false);
                    if swatch(ui, c, current, &hex).clicked() {
                        self.s.checkpoint("Änderung");
                        self.s.map.nodes[branch].color = Some(hex);
                    }
                }
            });
        }
        if depth == 1 && self.layout_kind == LayoutKind::Mindmap {
            ui.horizontal(|ui| {
                ui.label("Seite");
                let side = self.s.map.nodes[id].side;
                if ui.selectable_label(side == Side::Left, "links").clicked() && side != Side::Left {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[id].side = Side::Left;
                }
                if ui.selectable_label(side == Side::Right, "rechts").clicked() && side != Side::Right {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[id].side = Side::Right;
                }
            });
        }
        ui.add_space(8.0);
        ui.separator();
        ui.small(format!(
            "Ebene {depth} · {} Unterpunkte · {} Knoten gesamt",
            self.s.map.nodes[id].children.len(),
            self.s.map.count()
        ));
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let t = self.theme().clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);

        // Layout in Weltkoordinaten
        let lines = self.compute_lines(&painter);
        let map = &self.s.map;
        let measure = |id: NodeId, d: usize| {
            let n = &map.nodes[id];
            let fs = font_size(d);
            let bold = d <= 1 || n.bold;
            let key = (n.text.clone(), fs as u32, bold, WRAP[d.min(2)] as u32);
            let ls = &lines[&key];
            let w = ls
                .iter()
                .map(|l| painter.layout_no_wrap(l.clone(), FontId::new(fs, family(bold)), Color32::WHITE).size().x)
                .fold(0.0f32, f32::max);
            let pad = padding(d);
            let extra = if n.note.is_empty() { 0.0 } else { 14.0 };
            let w = (w + extra).max(if d == 0 { 80.0 } else { 24.0 });
            (w + 2.0 * pad.x, ls.len().max(1) as f32 * fs * 1.3 + 2.0 * pad.y)
        };
        let layout = layout::compute(&self.s.map, self.layout_kind, &measure);

        // Ansicht anpassen
        if self.fit_next {
            let b = layout.bounds;
            let zx = (area.width() - 80.0) / b.w.max(1.0);
            let zy = (area.height() - 80.0) / b.h.max(1.0);
            let fit = zx.min(zy);
            if fit >= 0.55 {
                self.zoom = fit.min(1.4);
                self.pan = -vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * self.zoom;
            } else {
                // Große Map: lesbar bleiben und das zentrale Thema zeigen
                self.zoom = 0.75;
                let (cx, cy) = layout.get(self.s.map.root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy) * self.zoom;
            }
            self.fit_next = false;
        }
        if let Some(id) = self.center_on.take() {
            if let Some(p) = layout.get(id) {
                let (cx, cy) = p.rect.center();
                let screen = area.center() + vec2(cx, cy) * self.zoom + self.pan;
                let margin = area.shrink(60.0);
                if !margin.contains(screen) {
                    self.pan = -vec2(cx, cy) * self.zoom;
                }
            }
        }

        // Zoom und Pan per Eingabe
        if resp.hovered() {
            let (zoom_delta, scroll, hover) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zoom_delta != 1.0 {
                let new = (self.zoom * zoom_delta).clamp(0.15, 4.0);
                if let Some(h) = hover {
                    let world = (h - area.center() - self.pan) / self.zoom;
                    self.pan = h - area.center() - world * new;
                }
                self.zoom = new;
            } else {
                self.pan += scroll;
            }
        }

        let z = self.zoom;
        let origin = area.center() + self.pan;
        let to_screen = |x: f32, y: f32| origin + vec2(x, y) * z;
        let to_world = |p: Pos2| {
            let v = (p - origin) / z;
            (v.x, v.y)
        };
        let srect = |r: &layout::Rect| Rect::from_min_size(to_screen(r.x, r.y), vec2(r.w, r.h) * z);

        // Punktraster
        let step = 28.0 * z;
        if step > 8.0 {
            let start = pos2(
                area.left() + (origin.x - area.left()).rem_euclid(step),
                area.top() + (origin.y - area.top()).rem_euclid(step),
            );
            let mut y = start.y;
            while y < area.bottom() {
                let mut x = start.x;
                while x < area.right() {
                    painter.circle_filled(pos2(x, y), 1.0, t.dots);
                    x += step;
                }
                y += step;
            }
        }

        // Kanten
        for p in &layout.placed {
            let Some(par) = self.s.map.nodes[p.id].parent else { continue };
            let Some(pp) = layout.get(par) else { continue };
            let (a, b) = edge_points(pp, p);
            let (a, b) = (to_screen(a.0, a.1), to_screen(b.0, b.1));
            let col = branch_color(&self.s.map, &t, p.id);
            let w = match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            } * z.sqrt();
            let pts = if p.dir == Dir::Down {
                let my = (a.y + b.y) / 2.0;
                [a, pos2(a.x, my), pos2(b.x, my), b]
            } else {
                let mx = (a.x + b.x) / 2.0;
                [a, pos2(mx, a.y), pos2(mx, b.y), b]
            };
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                pts,
                false,
                Color32::TRANSPARENT,
                Stroke::new(w, col),
            ));
        }

        // Knoten
        let hits: std::collections::HashSet<NodeId> = self.hits.iter().copied().collect();
        for p in &layout.placed {
            let n = &self.s.map.nodes[p.id];
            let r = srect(&p.rect);
            let col = branch_color(&self.s.map, &t, p.id);
            let fs = font_size(p.depth) * z;
            let bold = p.depth <= 1 || n.bold;
            let font = FontId::new(fs, family(bold));
            let key = (n.text.clone(), font_size(p.depth) as u32, bold, WRAP[p.depth.min(2)] as u32);
            let ls = &lines[&key];

            if hits.contains(&p.id) {
                painter.rect_filled(r.expand(4.0 * z), CornerRadius::same(8), t.search.gamma_multiply(0.7));
            }
            let text_col = match p.depth {
                0 => {
                    painter.rect_filled(r, CornerRadius::same((r.height() / 2.0).min(120.0) as u8), t.root_fill);
                    t.root_text
                }
                1 => {
                    painter.rect_filled(r, CornerRadius::same((9.0 * z).min(40.0) as u8), col);
                    // feiner Schatten unten für die handwerkliche Anmutung
                    painter.line_segment(
                        [r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)],
                        Stroke::new(2.0 * z, col.gamma_multiply(0.45)),
                    );
                    Color32::WHITE
                }
                _ => {
                    if let Some(bg) = n.background.as_deref().and_then(parse_hex) {
                        painter.rect_filled(r, CornerRadius::same((4.0 * z) as u8), bg);
                    }
                    painter.line_segment(
                        [r.left_bottom(), r.right_bottom()],
                        Stroke::new((if p.depth == 2 { 2.2 } else { 1.4 }) * z.sqrt(), col),
                    );
                    if n.link.is_some() {
                        t.link
                    } else {
                        t.text
                    }
                }
            };

            let pad = padding(p.depth) * z;
            let lh = font_size(p.depth) * 1.3 * z;
            let mut y = r.top() + pad.y;
            let note_space = if n.note.is_empty() { 0.0 } else { 14.0 * z };
            for l in ls {
                let (anchor, x) = if p.depth <= 1 || p.dir == Dir::Down {
                    (Align2::CENTER_TOP, r.center().x - note_space / 2.0)
                } else if p.dir == Dir::Left {
                    (Align2::RIGHT_TOP, r.right() - pad.x)
                } else {
                    (Align2::LEFT_TOP, r.left() + pad.x + note_space)
                };
                painter.text(pos2(x, y), anchor, l, font.clone(), text_col);
                y += lh;
            }
            if !n.note.is_empty() {
                let nx = if p.depth >= 2 && p.dir == Dir::Right { r.left() + pad.x + 5.0 * z } else { r.right() - pad.x - 5.0 * z };
                let ny = r.top() + pad.y + fs * 0.62;
                let nc = if p.depth <= 1 { text_col.gamma_multiply(0.85) } else { col };
                for k in 0..3 {
                    let yy = ny - 3.0 * z + k as f32 * 3.0 * z;
                    painter.line_segment([pos2(nx - 4.0 * z, yy), pos2(nx + 4.0 * z, yy)], Stroke::new(1.2 * z.sqrt(), nc));
                }
            }

            // Einklapp-Knopf
            if !n.children.is_empty() && p.id != self.s.map.root {
                let c = fold_button_pos(p, r);
                if n.folded {
                    painter.circle_filled(c, 9.0 * z.sqrt(), col);
                    painter.text(
                        c,
                        Align2::CENTER_CENTER,
                        format!("{}", n.children.len()),
                        FontId::new(10.0 * z.sqrt(), family(true)),
                        Color32::WHITE,
                    );
                } else if r.expand(14.0).contains(resp.hover_pos().unwrap_or(Pos2::ZERO)) {
                    painter.circle_filled(c, 7.0 * z.sqrt(), t.background);
                    painter.circle_stroke(c, 7.0 * z.sqrt(), Stroke::new(1.3, col));
                    painter.line_segment([c - vec2(3.5, 0.0) * z.sqrt(), c + vec2(3.5, 0.0) * z.sqrt()], Stroke::new(1.3, col));
                }
            }

            if p.id == self.s.sel {
                painter.rect_stroke(
                    r.expand(4.0),
                    CornerRadius::same(if p.depth == 0 { (r.height() / 2.0 + 4.0).min(120.0) as u8 } else { 10 }),
                    Stroke::new(2.0, t.select),
                    StrokeKind::Outside,
                );
            }
        }

        // Interaktion
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let hit_node = |pos: Pos2| -> Option<NodeId> {
            let (x, y) = to_world(pos);
            layout.hit(x, y)
        };
        let fold_hit = |pos: Pos2| -> Option<NodeId> {
            layout.placed.iter().find_map(|p| {
                let n = &self.s.map.nodes[p.id];
                if n.children.is_empty() || p.id == self.s.map.root {
                    return None;
                }
                let c = fold_button_pos(p, srect(&p.rect));
                (c.distance(pos) <= 10.0 * z.sqrt().max(1.0)).then_some(p.id)
            })
        };

        if resp.clicked() {
            if let Some(pos) = pointer {
                if let Some(id) = fold_hit(pos) {
                    self.commit_edit();
                    self.toggle_fold(id);
                } else if let Some(id) = hit_node(pos) {
                    let cmd = ui.input(|i| i.modifiers.command);
                    if cmd {
                        if let Some(l) = self.s.map.nodes[id].link.clone() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(l));
                        }
                    }
                    if self.edit.as_ref().map(|e| e.id) != Some(id) {
                        self.commit_edit();
                    }
                    self.s.sel = id;
                } else {
                    self.commit_edit();
                }
            }
        }
        if resp.double_clicked() {
            if let Some(id) = pointer.and_then(hit_node) {
                self.start_edit(id, false, None);
            } else if let Some(pos) = pointer {
                // Doppelklick ins Leere: neuer Hauptast
                let _ = pos;
                self.s.sel = self.s.map.root;
                self.add_child();
            }
        }
        if resp.drag_started() {
            if let Some(id) = pointer.and_then(hit_node) {
                if id != self.s.map.root {
                    self.commit_edit();
                    self.drag_node = Some(id);
                    self.s.sel = id;
                }
            }
        }
        if resp.dragged() {
            if self.drag_node.is_some() {
                self.drag_pos = pointer;
            } else {
                self.pan += resp.drag_delta();
            }
        }
        if let (Some(id), Some(pos)) = (self.drag_node, self.drag_pos) {
            let target = hit_node(pos).filter(|&t| t != id && !self.s.map.is_ancestor(id, t));
            if let Some(tid) = target {
                if let Some(tp) = layout.get(tid) {
                    painter.rect_stroke(srect(&tp.rect).expand(6.0), CornerRadius::same(10), Stroke::new(2.5, t.select), StrokeKind::Outside);
                }
            }
            painter.text(
                pos + vec2(14.0, 10.0),
                Align2::LEFT_TOP,
                self.s.map.nodes[id].text.lines().next().unwrap_or(""),
                FontId::new(13.0, family(true)),
                t.select,
            );
            if resp.drag_stopped() {
                if let Some(tid) = target {
                    if self.s.map.nodes[id].parent != Some(tid) {
                        self.s.checkpoint("Umhängen");
                        self.s.map.reparent(id, tid);
                        self.status = "Punkt umgehängt".into();
                    }
                } else if self.s.map.nodes[id].parent == Some(self.s.map.root) && self.layout_kind == LayoutKind::Mindmap {
                    let (wx, _) = to_world(pos);
                    let side = if wx < 0.0 { Side::Left } else { Side::Right };
                    if self.s.map.nodes[id].side != side {
                        self.s.checkpoint("Änderung");
                        self.s.map.nodes[id].side = side;
                    }
                }
                self.drag_node = None;
                self.drag_pos = None;
            }
        }
        if !resp.dragged() && !resp.drag_stopped() && self.drag_pos.is_none() {
            self.drag_node = None;
        }

        // Hover-Hinweis für Notizen
        if self.drag_node.is_none() {
            if let Some(id) = resp.hover_pos().and_then(hit_node) {
                let n = &self.s.map.nodes[id];
                if !n.note.is_empty() || n.link.is_some() {
                    let mut tip = n.note.clone();
                    if let Some(l) = &n.link {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        tip.push_str(&format!("{l}\n({})", keys("⌘-Klick öffnet den Link")));
                    }
                    resp.clone().on_hover_text_at_pointer(tip);
                }
            }
        }

        // Textfeld beim Bearbeiten
        let self_theme_bg = if t.dark { Color32::from_gray(30) } else { Color32::WHITE };
        let self_theme_sel = t.select;
        let mut finish: Option<bool> = None; // Some(true)=übernehmen, Some(false)=abbrechen
        let mut then_child = false;
        if let Some(e) = &mut self.edit {
            if let Some(p) = layout.get(e.id) {
                let r = srect(&p.rect).expand(3.0);
                let r = Rect::from_min_size(r.min, vec2(r.width().max(140.0 * z), r.height()));
                let enter = ui.input_mut(|i| {
                    let mut hit = false;
                    i.events.retain(|ev| match ev {
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift => {
                            hit = true;
                            false
                        }
                        _ => true,
                    });
                    hit
                });
                let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                let font = FontId::new(font_size(p.depth) * z, family(p.depth <= 1 || self.s.map.nodes[e.id].bold));
                let out = ui.put(
                    r,
                    egui::TextEdit::multiline(&mut e.text)
                        .font(font)
                        .desired_width(r.width())
                        .frame(egui::Frame::new().fill(self_theme_bg).inner_margin(egui::Margin::same(2)).stroke(Stroke::new(1.5, self_theme_sel)).corner_radius(CornerRadius::same(6)))
                        .margin(vec2(4.0, 2.0)),
                );
                if e.focus {
                    out.request_focus();
                    e.focus = false;
                } else if out.lost_focus() && !enter && !tab && !esc {
                    finish = Some(true);
                }
                if enter {
                    finish = Some(true);
                }
                if tab {
                    finish = Some(true);
                    then_child = true;
                }
                if esc {
                    finish = Some(false);
                }
            }
        }
        match finish {
            Some(true) => {
                let id = self.edit.as_ref().map(|e| e.id);
                let created = self.edit.as_ref().map(|e| e.created).unwrap_or(false);
                let empty = self.edit.as_ref().map(|e| e.text.trim().is_empty()).unwrap_or(false);
                if created && empty {
                    self.cancel_edit();
                } else {
                    self.commit_edit();
                    if then_child {
                        if let Some(id) = id {
                            self.s.sel = id;
                            self.add_child();
                        }
                    }
                }
            }
            Some(false) => self.cancel_edit(),
            None => {}
        }

        self.last_layout = Some(layout);
    }

    /// Zeilenumbruch für alle Knoten; Ergebnis wird zwischengespeichert.
    fn compute_lines(&mut self, painter: &egui::Painter) -> std::collections::HashMap<(String, u32, bool, u32), Vec<String>> {
        let mut out = std::collections::HashMap::new();
        for id in self.s.map.preorder() {
            let d = self.s.map.depth(id);
            let n = &self.s.map.nodes[id];
            let fs = font_size(d);
            let bold = d <= 1 || n.bold;
            let wrap = WRAP[d.min(2)];
            let key = (n.text.clone(), fs as u32, bold, wrap as u32);
            if out.contains_key(&key) {
                continue;
            }
            let ls = if let Some(c) = self.lines_cache.get(&key) {
                c.clone()
            } else {
                let font = FontId::new(fs, family(bold));
                let width = |s: &str| painter.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x;
                let ls = wrap_text(&n.text, wrap, &width);
                self.lines_cache.insert(key.clone(), ls.clone());
                ls
            };
            out.insert(key, ls);
        }
        if self.lines_cache.len() > 20_000 {
            self.lines_cache.clear();
        }
        out
    }

    fn help_windows(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new("Tastenkürzel").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("keys").num_columns(2).spacing(vec2(24.0, 6.0)).striped(true).show(ui, |ui| {
                for (k, what) in [
                    ("Tab", "Unterpunkt anlegen"),
                    ("Enter", "Nachbarpunkt anlegen"),
                    ("F2, Doppelklick, lostippen", "Text bearbeiten"),
                    ("Umschalt+Enter", "neue Zeile im Text"),
                    ("Esc", "Bearbeiten abbrechen"),
                    ("Leertaste", "ein- und ausklappen"),
                    ("Pfeiltasten", "navigieren"),
                    ("⌘↑ / ⌘↓", "Punkt verschieben"),
                    ("Entf", "Punkt löschen"),
                    ("⌘Z / ⇧⌘Z", "Rückgängig / Wiederholen"),
                    ("⌘N / ⌘O / ⌘S", "Neu / Öffnen / Speichern"),
                    ("⌘F", "Suchen"),
                    ("⌘0", "Einpassen"),
                    ("⌘ + Mausrad", "Zoomen"),
                    ("Fläche ziehen", "Ansicht verschieben"),
                    ("Punkt ziehen", "umhängen oder Seite wechseln"),
                    ("⌘-Klick", "Link öffnen"),
                ] {
                    ui.label(egui::RichText::new(keys(k)).strong());
                    ui.label(what);
                    ui.end_row();
                }
            });
        });
        self.show_help = open;
        let mut open = self.show_about;
        egui::Window::new("Über PJmind").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.heading(format!("PJmind {}", env!("CARGO_PKG_VERSION")));
            ui.label("Nativer Mindmap-Editor in Rust.");
            ui.add_space(6.0);
            ui.label("Code: MIT oder Apache-2.0");
            ui.label("Menüband nach dem Vorbild von GridCraft (MIT/Apache-2.0)");
            ui.label("Schrift: Fira Sans (SIL Open Font License)");
            ui.hyperlink_to("github.com/pjlabsdev/PJmind", "https://github.com/pjlabsdev/PJmind");
        });
        self.show_about = open;
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm {
            return;
        }
        let mut choice = None;
        egui::Window::new("Ungespeicherte Änderungen")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Die Mindmap hat ungespeicherte Änderungen.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Speichern").clicked() {
                        choice = Some(0);
                    }
                    if ui.button("Verwerfen").clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Abbrechen").clicked() {
                        choice = Some(2);
                    }
                });
            });
        if let Some(c) = choice {
            self.confirm = false;
            let p = std::mem::replace(&mut self.pending, Pending::None);
            match c {
                0 => {
                    if self.save(false) {
                        self.do_pending(p);
                    }
                }
                1 => {
                    self.s.dirty = false;
                    self.do_pending(p);
                }
                _ => {}
            }
            if self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn fold_button_pos(p: &Placed, r: Rect) -> Pos2 {
    let y = if p.depth >= 2 { r.bottom() } else { r.center().y };
    match p.dir {
        Dir::Right => pos2(r.right() + 9.0, y),
        Dir::Left => pos2(r.left() - 9.0, y),
        Dir::Down => pos2(r.center().x, r.bottom() + 9.0),
    }
}

fn swatch(ui: &mut egui::Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    if c == Color32::TRANSPARENT {
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        p.line_segment([rect.left_bottom() + vec2(5.0, -5.0), rect.right_top() + vec2(-5.0, 5.0)], Stroke::new(1.0, ui.visuals().weak_text_color()));
    } else {
        p.circle_filled(rect.center(), 8.0, c);
    }
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.on_hover_text(tip)
}

pub fn branch_color(map: &Map, t: &Theme, id: NodeId) -> Color32 {
    if let Some(c) = map.nodes[id].color.as_deref().and_then(parse_hex) {
        if map.depth(id) >= 1 {
            return c;
        }
    }
    let Some(b) = map.branch_of(id) else { return t.root_fill };
    if let Some(c) = map.nodes[b].color.as_deref().and_then(parse_hex) {
        return c;
    }
    let idx = map.nodes[map.root].children.iter().position(|&c| c == b).unwrap_or(0);
    t.branches[idx % t.branches.len()]
}

/// Bricht Text an Wortgrenzen um. Harte Zeilenumbrüche bleiben erhalten.
pub fn wrap_text(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && width(&cand) > max {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn sanitize(s: &str) -> String {
    let s: String = s
        .lines()
        .next()
        .unwrap_or("Mindmap")
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Mindmap".into()
    } else {
        s.chars().take(60).collect()
    }
}

fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "fira".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/FiraSans-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "fira-semibold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf"))),
    );
    if let Some(p) = fonts.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "fira".into());
    }
    let mut bold = vec!["fira-semibold".to_string()];
    if let Some(p) = fonts.families.get(&FontFamily::Proportional) {
        bold.extend(p.iter().filter(|f| f.as_str() != "fira").cloned());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
}

fn welcome_map() -> Map {
    let mut m = Map::new("PJmind");
    let a = m.add_child(m.root, "Loslegen");
    for t in [
        "Tab – Unterpunkt anlegen",
        "Enter – Nachbarpunkt anlegen",
        "Lostippen, F2 oder Doppelklick – Text ändern",
        "Leertaste – ein- und ausklappen",
        "Entf – Punkt löschen",
    ] {
        m.add_child(a, t);
    }
    let b = m.add_child(m.root, "Dateien");
    for t in [
        ".mm-Format, kompatibel mit Freeplane und FreeMind",
        "Export als Markdown, OPML und SVG",
        &keys("⌘S speichern, ⌘O öffnen"),
    ] {
        m.add_child(b, t);
    }
    let c = m.add_child(m.root, "Ansicht");
    for t in [
        "Mindmap, logisches Diagramm, Organigramm",
        "Themen: Papier, Nacht, Klar",
        &keys("⌘ + Mausrad zoomen, Fläche ziehen verschiebt"),
    ] {
        m.add_child(c, t);
    }
    let d = m.add_child(m.root, "Gestalten");
    let h = m.add_child(d, "Markierungen in Farbe");
    m.nodes[h].background = Some("#f7dcdc".into());
    let n = m.add_child(d, "Notizen an jedem Punkt");
    m.nodes[n].note = "Notizen erscheinen beim Darüberfahren und im Eigenschaften-Feld.".into();
    let l = m.add_child(d, &keys("Links mit ⌘-Klick öffnen"));
    m.nodes[l].link = Some("https://github.com/pjlabsdev/PJmind".into());
    m.add_child(d, "Punkte per Ziehen umhängen");
    m
}

impl eframe::App for PjMind {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        if ctx.input(|i| i.viewport().close_requested()) && self.s.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Pending::Close);
        }
        let title = format!("{}{} – PJmind", if self.s.dirty { "● " } else { "" }, self.title_text());
        if self.last_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        if self.style_dirty {
            self.apply_style(ctx);
            self.style_dirty = false;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Q)) {
            self.palette = Some(String::new());
            self.keytips.clear();
            // das „q“, das manche Systeme zusätzlich als Text senden, nicht in die Map tippen
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        if self.palette.is_none() {
            keytips::KeyTips::process(self, ctx);
        } else {
            self.keytips.clear();
        }
        if !self.keytips.active() && self.palette.is_none() {
            self.shortcuts(ctx);
        }

        let k = ribbon::Tok::of(self.theme());
        let bg = self.theme().background;
        chrome::title_bar(self, root);
        if self.backstage.is_some() {
            backstage::show(self, root);
            self.confirm_dialog(ctx);
            chrome::window_frame(self, ctx);
            return;
        }
        ribbon::show(self, root);
        chrome::status_bar(self, root);
        if self.show_panel {
            egui::Panel::right("inspector")
                .default_size(280.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(k.window).inner_margin(egui::Margin { left: 6, right: 8, top: 6, bottom: 4 }))
                .show(root, |ui| {
                    egui::Frame::new()
                        .fill(k.card)
                        .stroke(Stroke::new(1.0, k.border))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                        });
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg))
            .show(root, |ui| self.canvas(ui));
        self.confirm_dialog(ctx);
        self.help_windows(ctx);
        chrome::palette(self, ctx);
        chrome::window_frame(self, ctx);
        // AutoSave: speichert, sobald eine Änderung abgeschlossen ist
        if self.autosave && self.s.dirty && self.s.path.is_some() && self.edit.is_none() && !self.panel_snapshot && self.drag_node.is_none() {
            self.save(false);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let s = Settings {
            theme: self.theme,
            layout: Some(self.layout_kind),
            recent: self.recent.clone(),
            last_file: self.s.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            ribbon_collapsed: self.ribbon_collapsed,
            autosave: self.autosave,
            last_light: self.last_light,
        };
        eframe::set_value(storage, eframe::APP_KEY, &s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_on_words() {
        let w = |s: &str| s.chars().count() as f32 * 10.0;
        let l = wrap_text("eins zwei drei vier", 95.0, &w);
        assert_eq!(l, vec!["eins zwei", "drei vier"]);
        let l = wrap_text("a\nb", 1000.0, &w);
        assert_eq!(l, vec!["a", "b"]);
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("NISG 2026 / Lactosan"), "NISG 2026 Lactosan");
        assert_eq!(sanitize(""), "Mindmap");
    }
}
