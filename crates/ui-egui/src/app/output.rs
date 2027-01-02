//! Export, Drucken und SVG-Erzeugung der Map.

use super::*;
use crate::export::Selection;

#[cfg(not(target_arch = "wasm32"))]
mod shapes;
#[cfg(not(target_arch = "wasm32"))]
mod sheets;
#[cfg(not(target_arch = "wasm32"))]
mod slides;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod laws;
mod details;
mod views;
mod choice;
pub(crate) use choice::{ExportChoice, PagePick, SheetChoice, IN_EXCEL};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use sheets::{cuts, Cut};
pub(crate) use views::{on_paper, PaperView};

/// Über mehr Blätter wird eine Mindmap nicht gedruckt oder exportiert. So viele sind es nur, wenn ein
/// Thema sehr weit weg liegt; Rahmen und Schriftkopf auf jedem Blatt füllten dann den Speicher.
const MOST_SHEETS: u32 = 5_000;

/// Schreibt `<stem>.pdf` in `dir`. Unter Windows sperren manche PDF-Programme eine offene Datei:
/// Dann bekommt der nächste Ausdruck eine Nummer.
#[cfg(not(target_arch = "wasm32"))]
fn write_free(dir: &std::path::Path, stem: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let mut last = None;
    for n in 1..=20 {
        let path = dir.join(if n == 1 { format!("{stem}.pdf") } else { format!("{stem} ({n}).pdf") });
        match std::fs::write(&path, bytes) {
            Ok(()) => return Ok(path),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::ErrorKind::Other.into()))
}

/// Gezeichnete Seite als SVG, bei PDF und Druck mit ihrer Blattaufteilung.
pub(super) type Drawn = (String, Option<crate::page::Sheets>);

/// Auflösung von Bildern, die ein ganzes Blatt zeigen (Punkte je Zoll)
#[cfg(not(target_arch = "wasm32"))]
const SHEET_DPI: f32 = 300.0;

impl Mindfrei {
    /// Die gewählten Seiten der Map als SVG: `paged` mit Seitenaufteilung, sonst als Bild.
    #[cfg(not(target_arch = "wasm32"))]
    fn map_svgs(&mut self, scope: export::Scope, paged: bool) -> Result<Vec<Drawn>, String> {
        // jede Seite kurz zur aktuellen machen und mit demselben Zeichenkern wie der Bildschirm setzen
        let all = scope == export::Scope::All && self.s.map.page_count() > 1;
        let n = if all { self.s.map.page_count() } else { 1 };
        let back = self.s.map.page_index.min(self.s.map.pages.len());
        let mut svgs = Vec::new();
        let mut err = None;
        for j in 0..n {
            if all {
                if let Err(e) = self.s.map.switch_page(j) {
                    err = Some(e);
                    break;
                }
            }
            match self.svg_build(paged) {
                Ok(v) => svgs.push(v),
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        if all {
            let _ = self.s.map.switch_page(back);
        }
        err.map_or(Ok(svgs), Err)
    }

    /// Hilfs-App ohne Fenster mit der gewählten Map; helle Oberfläche, Schriften wie im Export.
    /// Die laufende App (Auswahl, Zwischenspeicher, Seite) bleibt dabei unberührt.
    #[cfg(not(target_arch = "wasm32"))]
    fn paper_app(&self, sel: &Selection) -> Result<(Mindfrei, export::Scope), String> {
        let lang = crate::i18n::current().code;
        let ui_font = render::UI_FONT.with(|c| c.get());
        let ctx = egui::Context::default();
        let settings = Settings {
            theme: self.theme,
            canvas_mode: self.paper_mode(),
            ui_mode: UiMode::Light,
            ui_font: Some(crate::fonts::DEFAULT.into()),
            ui_accent: self.ui_accent.clone(),
            gantt_week_label: self.gantt.week_label,
            gantt_critical: self.gantt.critical,
            gantt_baseline: self.gantt.baseline,
            gantt_overdue: self.gantt.overdue,
            gantt_summary: self.gantt.summary,
            behaviour: self.beh.clone(),
            ..Default::default()
        };
        let mut app = Mindfrei::with_settings(&ctx, settings);
        crate::i18n::set(Some(lang));
        render::UI_FONT.with(|c| c.set(ui_font));
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let mut map = self.s.map.clone();
        // die Astfarben hängen an der Reihenfolge der Hauptäste: festhalten, bevor welche wegfallen
        // ein einzelner Ast wird als Mindmap neu eingefärbt, in Diagrammen und Listen behält er seine Farbe
        let keep = match sel.branches[..] {
            [] => Vec::new(),
            [one] if sel.view == export::View::Map || map.nodes.get(one).is_none_or(|n| !n.alive) => Vec::new(),
            [one] => map.nodes[one].children.clone(),
            _ => map.nodes[map.root].children.clone(),
        };
        if !keep.is_empty() && draw::design_of(&map).is_none() {
            let theme = self.view_theme();
            for id in keep {
                if map.nodes[id].color.is_none() {
                    map.nodes[id].color = Some(to_hex(branch_color(&map, &theme, id)));
                }
            }
        }
        let (map, scope) = sel.apply(&map, false)?;
        app.s = Session::new(map);
        app.s.path = self.s.path.clone();
        *app.images.base.borrow_mut() = self.s.folder();
        app.load_map_fonts_now(&ctx);
        Ok((app, scope))
    }

    /// Das Gewählte gezeichnet: `paged` auf Blättern (PDF, Druck, Vorschau, Bilder als ganzes Blatt),
    /// sonst ein Bild je Seite.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drawn(&mut self, sel: &Selection, paged: bool) -> Result<Vec<Drawn>, String> {
        mindfrei_core::watch::step("Zeichnen", || self.drawn_views(sel, paged))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn drawn_views(&mut self, sel: &Selection, paged: bool) -> Result<Vec<Drawn>, String> {
        let mut out = Vec::new();
        // bei „Alles“ fallen Ansichten ohne Inhalt weg
        for one in sel.singles() {
            out.extend(self.drawn_view(&one, paged)?);
        }
        if out.is_empty() {
            return Err(crate::i18n::tr(views::nothing_in(sel.view)).into());
        }
        if paged { sheets::arrange(out, &sel.sheets, sel.per_sheet) } else { Ok(out) }
    }

    /// Eine einzelne Ansicht gezeichnet; leer, wenn sie nichts zu zeigen hat.
    #[cfg(not(target_arch = "wasm32"))]
    fn drawn_view(&mut self, sel: &Selection, paged: bool) -> Result<Vec<Drawn>, String> {
        if sel.view == export::View::Map && sel.keeps_map(&self.s.map) {
            // Markierungen so, wie sie verlangt sind, nicht wie die Arbeitsfläche sie zeigt
            let markup = std::mem::replace(&mut self.review.markup, sel.markup.unwrap_or_default());
            let out = self.map_svgs(sel.scope, paged);
            self.review.markup = markup;
            return out;
        }
        fonts_rt::with_own_fonts(|| {
            let (mut app, scope) = self.paper_app(sel)?;
            if sel.view == export::View::Map {
                // Original und Ergebnis sind schon entschieden, da gibt es nichts mehr zu zeigen
                app.review.markup = sel.markup.unwrap_or_default();
                app.map_svgs(scope, paged)
            } else {
                app.view_svgs(sel, scope, paged)
            }
        })
    }

    /// Farben der Hauptäste, wie sie die Arbeitsfläche zeigt, fest eintragen.
    #[cfg(not(target_arch = "wasm32"))]
    fn fix_branch_colors(&self, map: &mut crate::model::Map) {
        if draw::design_of(map).is_some() {
            return;
        }
        let theme = self.view_theme();
        for id in map.nodes[map.root].children.clone() {
            if map.nodes[id].color.is_none() {
                map.nodes[id].color = Some(to_hex(branch_color(map, &theme, id)));
            }
        }
    }

    /// Inhalt der Exportdateien: PDF und Dokumente eine Datei, Bilder und SVG eine je Seite.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export_pages(&mut self, kind: &str, sel: &Selection) -> Result<Vec<Vec<u8>>, String> {
        mindfrei_core::watch::task("Export berechnen", || self.export_parts(kind, sel), |r| r.as_ref().ok().map(|v| v.iter().map(Vec::len).sum()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_parts(&mut self, kind: &str, sel: &Selection) -> Result<Vec<Vec<u8>>, String> {
        let kind = if kind == "jpeg" { "jpg" } else { kind };
        mindfrei_core::office::set_language(&self.spell_lang());
        if kind == "xlsx" {
            // Balken und Karten in den Farben, die gerade zu sehen sind
            let mut map = self.s.map.clone();
            self.fix_branch_colors(&mut map);
            return export::workbook(&map, kind, sel).unwrap_or_else(|| Err(kind.into())).map(|b| vec![b]);
        }
        if !export::RENDERED.contains(&kind) {
            let pngs = if kind == "pptx" { Some(self.export_pages("png", &sel.one_per_page())?) } else { None };
            let (map, scope) = sel.for_document(kind).apply(&self.s.map, true)?;
            return Ok(vec![export::document(&mindfrei_core::engine::with_pictures(&self.s, map, kind), kind, scope, pngs.as_deref())?]);
        }
        if kind == "pdf" {
            let (svgs, tags) = pdf_tags::collect(|| self.drawn(sel, true));
            let svgs = svgs?;
            let parts: Vec<(String, crate::page::Sheets)> = svgs.into_iter().filter_map(|(s, sh)| sh.map(|sh| (s, sh))).collect();
            let about = mindfrei_core::props::DocProps::of(&self.s.map);
            let topic = mindfrei_core::props::DocProps::title_of(&self.s.map).split_whitespace().collect::<Vec<_>>().join(" ");
            let title = if topic.is_empty() { self.doc_name() } else { topic };
            return Ok(vec![titled_pdf(render_pdf_multi(&parts)?, &title, &about, &tags, &self.spell_lang())]);
        }
        let svgs = self.drawn(sel, sel.on_sheet)?;
        // ein ganzes Blatt soll sich drucken lassen; PostScript rechnet fest mit zwei Punkten je Einheit
        let dpi = if sel.on_sheet && !matches!(kind, "eps" | "ps") { SHEET_DPI / 72.0 } else { 2.0 };
        // jedes Blatt eine eigene Datei
        sheets::affordable(svgs.into_iter().flat_map(cuts).collect())?
            .iter()
            .map(|c| {
                let svg = c.svg();
                if kind == "svg" {
                    return Ok(svg.into_bytes());
                }
                let png = render_png_at(&svg, dpi)?;
                match kind {
                    "png" => Ok(png),
                    "eps" | "ps" => postscript(&png, kind == "eps"),
                    _ => convert_image(&png, kind),
                }
            })
            .collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export(&mut self, kind: &str) {
        self.commit_edit();
        self.exported = None;
        let base = self.doc_name();
        let sel = match self.selection_for(kind) {
            Ok(s) => s,
            Err(e) => return self.failed(&format!("Export fehlgeschlagen: {e}")),
        };
        let base = match sel.view {
            export::View::Map => base,
            export::View::All => format!("{base} – {}", crate::i18n::tr("Alles")),
            v => format!("{base} – {}", crate::i18n::tr(v.name())),
        };
        let parts = match self.export_pages(kind, &sel) {
            Ok(b) => b,
            Err(e) => return self.failed(&format!("Export fehlgeschlagen: {e}")),
        };
        let dlg = native::FileDlg::new().add_filter(backstage::type_name(kind), &[kind]).set_directory(self.save_dir()).set_file_name(format!("{base}.{kind}"));
        if let Some(p) = dlg.save_file() {
            self.write_export(kind, &p, &parts);
        }
    }

    /// Schreibt die Teile eines Exports nach `p`; dass genau diese Datei ersetzt wird, hat der
    /// Benutzer schon bestätigt. `true`, wenn alles geschrieben ist.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn write_export(&mut self, kind: &str, p: &std::path::Path, parts: &[Vec<u8>]) -> bool {
        let total = parts.len();
        let sources: Vec<PathBuf> = self.s.path.iter().cloned().collect();
        let none = Default::default();
        // der Speicherdialog fragt nur nach dem Basisnamen; bei nummerierten Dateien nach genau diesen fragen
        let (targets, mode) = match export::plan(p, total, &sources, export::Overwrite::Chosen, &none) {
            Ok(t) => (t, export::Overwrite::Chosen),
            Err(e) => match export::plan(p, total, &sources, export::Overwrite::All, &none) {
                Ok(t) if confirm_replace(&export::existing(&t)) => (t, export::Overwrite::All),
                Ok(_) => return false,
                Err(_) => {
                    self.failed(&format!("Export fehlgeschlagen: {e}"));
                    return false;
                }
            },
        };
        // wie bei „Speichern unter“: Was ein anderes Fenster offen hat, bleibt unberührt
        if targets.iter().any(|t| windows::taken_elsewhere(self, t)) {
            self.failed("Diese Datei ist in einem anderen Fenster offen. Bitte einen anderen Namen wählen oder sie dort zuerst schließen.");
            return false;
        }
        if let Err(e) = export::write(&targets, parts, mode) {
            self.failed(&format!("Export fehlgeschlagen: {e}"));
            return false;
        }
        self.status = if total > 1 { format!("Exportiert: {} Dateien ({})", total, p.display()) } else { format!("Exportiert: {}", p.display()) };
        self.exported = targets.first().cloned();
        // wie „Datei nach dem Veröffentlichen öffnen“ in Office
        if kind == "pdf" && self.beh.open_pdf {
            // geht das Öffnen schief, steht gleich nur noch das in der Statusleiste
            self.log_status();
            self.open_outside(p);
        }
        true
    }

    /// Die Auswahl der Druckseite als PDF.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn print_pdf(&mut self) -> Result<Vec<u8>, String> {
        self.commit_edit();
        self.export_selection().and_then(|sel| self.export_pages("pdf", &sel)).and_then(|v| v.into_iter().next().ok_or_else(|| "nichts zu drucken".into()))
    }

    /// Drucken: PDF mit der Seiteneinrichtung erzeugen und im Standardprogramm öffnen.
    #[cfg(not(target_arch = "wasm32"))]
    /// `false`: nichts geöffnet, ein Hinweis sagt, warum.
    pub(super) fn print(&mut self) -> bool {
        match self.print_pdf() {
            Ok(pdf) => {
                let name = sanitize(&self.s.map.nodes[self.s.map.root].text);
                let path = match write_free(&std::env::temp_dir(), &format!("{name}-Druck"), &pdf) {
                    Ok(p) => p,
                    Err(e) => {
                        self.failed(&format!("Drucken fehlgeschlagen: {e}"));
                        return false;
                    }
                };
                self.status = "Druckvorschau geöffnet – dort drucken".into();
                self.open_outside(&path);
                true
            }
            Err(e) => {
                self.failed(&format!("Drucken fehlgeschlagen: {e}"));
                false
            }
        }
    }

    /// Werte der Platzhalter (Kopfzeile, Schriftkopf) für Blatt `n` von allen `sheets`.
    pub(super) fn page_vars(&self, page: &crate::page::PageSetup, sheets: &crate::page::Sheets, n: u32) -> crate::page::PageVars {
        let title = self.s.map.nodes[self.s.map.root].text.lines().next().unwrap_or_default().to_string();
        let file = self.s.path.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        // gedruckt wird immer auf ein Blatt, auch wenn die Arbeitsfläche unbegrenzt ist
        let format = crate::i18n::tr_dyn(&crate::page::PageSetup { canvas: true, ..page.clone() }.short_label_for(sheets.page));
        crate::page::PageVars { title, file, date: crate::engine::today_string(), page: n, pages: sheets.count(), scale: crate::page::scale_ratio(sheets.scale), format }
    }

    /// Blätter des gewählten Papierformats um die Map, in Weltkoordinaten – so, wie Drucken und
    /// PDF die Map setzen. `None`, wenn die Arbeitsfläche unbegrenzt ist.
    pub(super) fn sheet_for(&self, painter: &egui::Painter, lines: &Lines, layout: &Layout) -> Option<Sheet> {
        let mut setup = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode)?;
        if !setup.canvas || self.view_root.is_some() {
            return None;
        }
        let e = self.drawn_extent(painter, lines, layout);
        let b = layout.bounds;
        let content = if e.is_positive() { e } else { Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h)) };
        let c = (content.min.x, content.min.y, content.width(), content.height());
        // Blatt fixieren: Lage beim ersten Zeigen festhalten, danach wandert es nicht mehr mit
        let new_pin = match setup.pin_needed(c) {
            Some(p) => {
                setup.pin = Some(p);
                true
            }
            None => false,
        };
        let sheets = setup.sheets(c);
        let (ww, wh) = sheets.world_size();
        let block = Rect::from_min_size(pos2(sheets.origin.0, sheets.origin.1), vec2(ww, wh));
        let [l, t, r, b] = setup.insets();
        let z = sheets.scale;
        let inner = Rect::from_min_max(block.min + vec2(l, t) / z, block.max - vec2(r, b) / z);
        Some(Sheet { setup, sheets, block, inner, new_pin })
    }

    /// Umriss von allem, was gezeichnet wird, auch der Beziehungsbögen (Weltkoordinaten).
    pub(super) fn drawn_extent(&self, painter: &egui::Painter, lines: &Lines, layout: &Layout) -> Rect {
        let theme = self.view_theme();
        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(painter, s, size, bold);
        let none = std::collections::HashSet::new();
        let seen = self.seen_map();
        draw::Scene {
            map: seen.as_deref().unwrap_or(&self.s.map),
            layout,
            theme: &theme,
            lines: &lines_fn,
            text_w: &tw,
            z: 1.0,
            origin: Pos2::ZERO,
            selected: None,
            multi: &none,
            images: &self.images,
            clip: None,
            hits: &none,
            sel_arrow: None,
            hover: None,
            ui: false,
            show: Default::default(),
        }
        .extent()
    }

    /// Ganze Map als SVG – mit demselben Zeichenkern wie der Bildschirm.
    #[cfg(test)]
    pub(super) fn svg_string(&mut self, paged: bool) -> Option<String> {
        self.svg_build(paged).ok().map(|r| r.0)
    }

    /// Map auf ihren Blättern als SVG, mit der Seitenaufteilung für das PDF.
    #[cfg(test)]
    pub(super) fn svg_paged(&mut self) -> Option<(String, crate::page::Sheets)> {
        self.svg_build(true).ok().and_then(|(s, sh)| sh.map(|sh| (s, sh)))
    }

    /// Map als SVG, `paged` auf ihren Blättern; sonst der Grund, warum es nicht geht.
    pub(super) fn svg_build(&mut self, paged: bool) -> Result<Drawn, String> {
        let ctx = self.ctx.clone().ok_or("keine Ansicht")?;
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let saved = self.view_root.take();
        // Größen können noch von einer anderen Anordnung stammen (Blasen brauchen mehr Platz)
        self.sizes.get_mut().clear();
        let lines = self.compute_lines(&painter);
        let layout = self.make_layout(&painter, &lines, self.s.map.root);
        self.view_root = saved;
        let theme = self.view_theme();
        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
        let hits = std::collections::HashSet::new();
        let empty_set = std::collections::HashSet::new();
        let seen = self.seen_map();
        let mut map = std::borrow::Cow::Borrowed(seen.as_deref().unwrap_or(&self.s.map));
        // Blätter ohne Hintergrundfarbe bekommen auch den Hintergrund eines Designs nicht
        let bare = paged && map.style.page.as_deref().is_some_and(|p| !crate::page::PageSetup::decode(p).background);
        if bare && map.style.texture.as_deref() == Some("design") {
            map.to_mut().style.texture = None;
        }
        let map = &*map;
        // ohne Papierfarbe steht das Raster auf Weiß
        let mut paper = theme.clone();
        if bare {
            paper.background = Color32::WHITE;
            paper.text = Color32::from_gray(40);
        }
        // Rahmen aus allem, was gezeichnet wird – Beziehungsbögen und Sprechblasen ragen über die Punkte hinaus
        let mut framed = layout.clone();
        {
            let probe = draw::Scene {
                map,
                layout: &layout,
                theme: &theme,
                lines: &lines_fn,
                text_w: &tw,
                z: 1.0,
                origin: Pos2::ZERO,
                selected: None,
                multi: &empty_set,
                images: &self.images,
                clip: None,
                hits: &hits,
                sel_arrow: None,
                hover: None,
                ui: false,
                show: draw::Show { markup: Some(self.review.markup), ..Default::default() },
            };
            let e = probe.extent();
            if e.is_positive() {
                framed.bounds = crate::layout::Rect { x: e.min.x, y: e.min.y, w: e.width(), h: e.height() };
            }
        }
        let no_bg = crate::theme::is_no_color(self.s.map.style.background.as_deref());
        let page = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        let b = framed.bounds;
        let sheets = paged.then(|| page.sheets((b.x, b.y, b.w, b.h)));
        let build = |size: (f32, f32), origin: Pos2, z: f32| {
            let scene = draw::Scene {
                map,
                layout: &layout,
                theme: &theme,
                lines: &lines_fn,
                text_w: &tw,
                z,
                origin,
                selected: None,
                multi: &empty_set,
                images: &self.images,
                clip: None,
                hits: &hits,
                sel_arrow: None,
                hover: None,
                ui: false,
                show: draw::Show { markup: Some(self.review.markup), paper: sheets.as_ref(), ..Default::default() },
            };
            let mut pen = draw::SvgPen { out: String::new(), images: &self.images, size: Some(size) };
            scene.svg(&mut pen, size, &paper);
            pen.out
        };
        match &sheets {
            Some(sheets) => {
                if sheets.count() > MOST_SHEETS {
                    return Err(crate::i18n::trf("Die Mindmap reicht über {} Blätter. Bitte „Auf eine Seite einpassen“ nehmen, kleiner skalieren oder weit entfernte Themen näher holen.", &[&sheets.count()]));
                }
                let vars = |n: u32| self.page_vars(&page, sheets, n);
                Ok((draw::svg_page(&build, &theme, &page, sheets, no_bg, &vars), Some(*sheets)))
            }
            None => Ok((draw::svg_document(&build, &framed, &theme, no_bg), None)),
        }
    }
}

/// Rückfrage vor dem Ersetzen genau dieser vorhandenen Dateien.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn confirm_replace(files: &[PathBuf]) -> bool {
    let names: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
    native::confirm(crate::i18n::tr("Exportieren"), &format!("{}\n\n{}", crate::i18n::tr("Diese Dateien gibt es schon. Ersetzen?"), names.join("\n")))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod print_file_tests {
    #[test]
    fn a_locked_print_file_gets_a_number() {
        let d = std::env::temp_dir().join(format!("mindfrei-druckdatei-{}", std::process::id()));
        // ein Ordner dieses Namens lässt sich so wenig überschreiben wie eine gesperrte Datei
        std::fs::create_dir_all(d.join("Plan-Druck.pdf")).unwrap();
        assert_eq!(super::write_free(&d, "Plan-Druck", b"x").unwrap(), d.join("Plan-Druck (2).pdf"));
        assert_eq!(super::write_free(&d, "Neu", b"x").unwrap(), d.join("Neu.pdf"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
