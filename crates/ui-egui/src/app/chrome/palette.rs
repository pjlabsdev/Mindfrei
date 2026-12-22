//! Befehlssuche.

use super::*;

// ---------- Befehlssuche ----------

/// Alle Befehle mit Namen, für die Befehlssuche (Alt+Q).
pub const COMMANDS: &[(&str, &str)] = &[
    ("Unterpunkt anlegen", "node.child"),
    ("Nachbarpunkt anlegen", "node.sibling"),
    ("Hauptast anlegen", "node.main"),
    ("Text bearbeiten", "node.edit"),
    ("Punkt löschen", "node.delete"),
    ("Nach oben verschieben", "node.up"),
    ("Nach unten verschieben", "node.down"),
    ("Eine Ebene tiefer", "node.indent"),
    ("Eine Ebene höher", "node.outdent"),
    ("Zum zentralen Thema", "node.home"),
    ("Ein- oder ausklappen", "node.fold"),
    ("Fett", "node.bold"),
    ("Notiz bearbeiten", "node.note"),
    ("Link bearbeiten", "node.link"),
    ("Link öffnen", "node.openLink"),
    ("Kopieren", "edit.copy"),
    ("Ausschneiden", "edit.cut"),
    ("Einfügen", "edit.paste"),
    ("Nur Text kopieren", "edit.copy.text"),
    ("Thema ohne Unterpunkte kopieren", "edit.copy.topic"),
    ("Nur Text einfügen", "edit.paste.text"),
    ("Einfügen mit Format des Ziels", "edit.paste.target"),
    ("Einfügen ohne Unterpunkte", "edit.paste.topic"),
    ("Duplizieren", "edit.duplicate"),
    ("Rückgängig", "edit.undo"),
    ("Wiederholen", "edit.redo"),
    ("Anordnung: Mindmap", "layout.mindmap"),
    ("Anordnung: Logisches Diagramm", "layout.logic"),
    ("Anordnung: Organigramm", "layout.org"),
    ("Ausrichtung: Beidseitig", "direction.both"),
    ("Ausrichtung: Rechts", "direction.right"),
    ("Ausrichtung: Links", "direction.left"),
    ("Ausrichtung: Oben und unten", "direction.vertical"),
    ("Ausrichtung: Unten", "direction.down"),
    ("Ausrichtung: Oben", "direction.up"),
    ("Freie Lage ein/aus", "layout.freeMove"),
    ("Design: Standard", "design.Standard"),
    ("Design: Wissen", "design.Wissen"),
    ("Design: Modern", "design.Modern"),
    ("Design: Engel", "design.Engel"),
    ("Design: Dreifarbig", "design.Dreifarbig"),
    ("Design: Zeitachse", "design.Zeitachse"),
    ("Design: Papierbogen", "design.Papierbogen"),
    ("Design: Schwarzgold", "design.Schwarzgold"),
    ("Design: Minimalismus", "design.Minimalismus"),
    ("Design: Frische", "design.Frische"),
    ("Design: Waldluft", "design.Waldluft"),
    ("Design: Sommertag", "design.Sommertag"),
    ("Design: Standard dunkel", "design.Standard dunkel"),
    ("Design: Wissen dunkel", "design.Wissen dunkel"),
    ("Design: Modern dunkel", "design.Modern dunkel"),
    ("Design: Science-Fiction", "design.Science-Fiction"),
    ("Dunkelmodus umschalten", "view.darkMode"),
    ("Oberfläche hell", "view.uiLight"),
    ("Oberfläche dunkel", "view.uiDark"),
    ("Oberfläche wie das System", "view.uiSystem"),
    ("Arbeitsfläche hell/dunkel umschalten", "view.paperToggle"),
    ("Papierformat: unbegrenzt", "paper.none"),
    ("Papierformat: DIN A4", "paper.A4"),
    ("Papierformat: DIN A3", "paper.A3"),
    ("Papierformat: DIN A5", "paper.A5"),
    ("Papierformat: US Letter", "paper.Letter"),
    ("Papierformat: US Legal", "paper.Legal"),
    ("Papier hochkant", "paper.portrait"),
    ("Papier quer", "paper.landscape"),
    ("Papier hoch/quer automatisch", "paper.auto"),
    ("Blatt fixieren (an/aus)", "paper.fix"),
    ("Blatt neu an der Map ausrichten", "paper.realign"),
    ("Kopfzeile: Titel · Datum · Seite", "paper.headerDefault"),
    ("Kopfzeile entfernen", "paper.headerNone"),
    ("Schriftkopf bearbeiten", "view.titleBlock"),
    ("Schriftkopf-Vorlage: Standard", "paper.tb.standard"),
    ("Schriftkopf-Vorlage: Kompakt", "paper.tb.compact"),
    ("Schriftkopf-Vorlage: Technisch", "paper.tb.technical"),
    ("Schriftkopf-Vorlage: Projekt", "paper.tb.project"),
    ("Schriftkopf-Vorlage: Nur Titel", "paper.tb.minimal"),
    ("Schriftkopf-Vorlage: ISO 7200", "paper.tb.iso7200"),
    ("Schriftkopf-Vorlage: Werkstatt", "paper.tb.workshop"),
    ("Schriftkopf-Vorlage: Bauplan", "paper.tb.building"),
    ("Schriftkopf-Vorlage: Dokumentenlenkung", "paper.tb.quality"),
    ("Schriftkopf-Vorlage: Besprechung", "paper.tb.meeting"),
    ("Normblatt-Vorlagen verwalten", "view.sheetManager"),
    ("Als Normblatt-Vorlage speichern", "view.sheetSave"),
    ("Normblatt-Vorlage importieren", "view.sheetImport"),
    ("Normblatt-Vorlage exportieren", "view.sheetExport"),
    ("Rahmen: ohne", "paper.frame.none"),
    ("Rahmen: einfach", "paper.frame.simple"),
    ("Rahmen: Norm (ISO 5457)", "paper.frame.norm"),
    ("Arbeitsfläche hell (Druckansicht)", "view.paperLight"),
    ("Arbeitsfläche dunkel", "view.paperDark"),
    ("Arbeitsfläche wie die Oberfläche", "view.paperUi"),
    ("Einpassen", "view.fit"),
    ("Vergrößern", "view.zoomIn"),
    ("Verkleinern", "view.zoomOut"),
    ("Zoom 100 %", "view.zoom100"),
    ("Alles einklappen", "view.collapseAll"),
    ("Alles ausklappen", "view.expandAll"),
    ("Eigenschaften ein/aus", "view.panel"),
    ("Menüband minimieren/anzeigen", "view.ribbon"),
    ("Suchen", "find"),
    ("Nächster Treffer", "find.next"),
    ("Neue Mindmap", "file.new"),
    ("Öffnen", "file.open"),
    ("Speichern", "file.save"),
    ("Speichern unter", "file.saveAs"),
    ("Exportieren als Markdown", "file.export.md"),
    ("Exportieren als OPML", "file.export.opml"),
    ("Exportieren als SVG", "file.export.svg"),
    ("Exportieren als PNG", "file.export.png"),
    ("Exportieren als PDF", "file.export.pdf"),
    ("Exportieren als HTML", "file.export.html"),
    ("Importieren (OPML, Markdown, XMind)", "file.import"),
    ("Freies Thema einfügen", "node.floating"),
    ("Nach Updates suchen", "help.update"),
    ("Einstellungen", "file.options"),
    ("Einstellungen exportieren", "settings.export"),
    ("Einstellungen importieren", "settings.import"),
    ("Alles auswählen", "edit.selectAll"),
    ("Gleiche Ebene auswählen", "select.sameLevel"),
    ("Nächste Ebene auswählen", "select.nextLevel"),
    ("Gleichen Typ auswählen", "select.sameType"),
    ("Ast auswählen", "select.branch"),
    ("Auswahl umkehren", "select.invert"),
    ("Alle freien Themen", "select.with.floating"),
    ("Alle Umrandungen", "select.with.boundary"),
    ("Alle Zusammenfassungen", "select.with.summary"),
    ("Alle Callouts", "select.with.callout"),
    ("Alle Themen mit Beziehung", "select.with.arrow"),
    ("Alle Themen mit Notiz", "select.with.note"),
    ("Alle Aufgaben", "select.with.task"),
    ("Alle gesperrten Themen", "select.with.locked"),
    ("An den Anfang", "node.moveTop"),
    ("An das Ende", "node.moveBottom"),
    ("In Unterthema kopieren", "node.copyInto"),
    ("Thema teilen (je Zeile)", "node.split"),
    ("Themen zusammenführen", "node.merge"),
    ("Sperren / Entsperren", "node.lock"),
    ("Mehrere Themen", "edit.addMultiple"),
    ("Inhalte einfügen", "edit.pasteSpecial"),
    ("Klebezettel", "node.sticky"),
    ("Links beidseitig", "node.linkBoth"),
    ("Anhang", "node.attachment"),
    ("Tags verwalten", "tags.manage"),
    ("Tag-Gruppen", "tags.groupsEdit"),
    ("Erinnerung", "node.remindEdit"),
    ("Rechtschreibung", "spell.dialog"),
    ("Bild zuschneiden", "image.cropEdit"),
    ("Bild rechts drehen", "image.rotateRight"),
    ("Bild links drehen", "image.rotateLeft"),
    ("Bild waagrecht spiegeln", "image.flipH"),
    ("Bild senkrecht spiegeln", "image.flipV"),
    ("Bildschatten ein/aus", "image.shadow"),
    ("Bild zurücksetzen", "image.reset"),
    ("Bild komprimieren", "image.compress"),
    ("Bild kopieren", "image.copy"),
    ("Bild als Datei speichern", "image.saveAs"),
    ("Bild entfernen", "image.remove"),
    ("Register Bildformat öffnen", "image.tab"),
    ("Beim Schreiben prüfen", "spell.toggle"),
    ("Hintergrundbild", "style.bgImage"),
    ("Schatten", "node.shadow"),
    ("Hochgestellt", "format.script.super"),
    ("Tiefgestellt", "format.script.sub"),
    ("Form: Ellipse", "node.shape.ellipse"),
    ("Form: Raute", "node.shape.diamond"),
    ("Form: Sechseck", "node.shape.hexagon"),
    ("Form: Wolke", "node.shape.cloud"),
    ("Form: Parallelogramm", "node.shape.parallelogram"),
    ("Form: Achteck", "node.shape.octagon"),
    ("Form: Pfeil", "node.shape.arrow"),
    ("Form: Sprechblase", "node.shape.speech"),
    ("Form: Zylinder", "node.shape.cylinder"),
    ("Form: Welle", "node.shape.wave"),
    ("Form: Kreis", "node.shape.circle"),
    ("Form: Blume", "node.shape.flower"),
    ("Form: Explosion", "node.shape.burst"),
    ("Form: Herz", "node.shape.heart"),
    ("Form: Stern", "node.shape.star"),
    ("Form: Dreieck", "node.shape.triangle"),
    ("Form: Etikett", "node.shape.tag"),
    ("Form: Laubblatt", "node.shape.leaf"),
    ("Form wie das Design", "node.shape.auto"),
    ("Dateien zusammenführen (als Ast)", "file.merge"),
    ("Dateien zusammenführen (als Seiten)", "file.mergePages"),
    ("Ordnerstruktur importieren", "file.importFolder"),
    ("Exportieren: Inhalt wählen", "file.exportPage"),
    ("Ast exportieren", "file.exportBranch"),
    ("Termine als Kalender exportieren (.ics)", "file.exportCalendar"),
    ("Aufgaben als Tabelle exportieren (.csv)", "file.exportTasks"),
    ("Meilenstein", "task.milestone"),
    ("Kanban: nach Name sortieren", "kanban.sort.text"),
    ("Kanban: nach Termin sortieren", "kanban.sort.due"),
    ("Kanban: nach Priorität sortieren", "kanban.sort.priority"),
    ("Kanban: nach Fortschritt sortieren", "kanban.sort.progress"),
    ("Stapelexport", "file.exportBatch"),
    ("Versionen", "file.versions"),
    ("Version sichern", "file.backup"),
    ("Thema davor einfügen", "node.before"),
    ("Elternthema einfügen", "node.parent"),
    ("Beziehung zeichnen", "arrow.start"),
    ("Umrandung ein/aus", "node.boundary"),
    ("Zusammenfassung ein/aus", "node.summary"),
    ("Aufgabe bearbeiten", "node.taskEdit"),
    ("Tags bearbeiten", "node.tagsEdit"),
    ("Anordnung: Rechts", "layout.right"),
    ("Anordnung: Links", "layout.left"),
    ("Anordnung: Baum", "layout.tree"),
    ("Anordnung: Zeitachse", "layout.timeline"),
    ("Anordnung: Fischgräte", "layout.fishbone"),
    ("Ansicht: Gliederung", "view.outline"),
    ("Ansicht: Mindmap", "view.map"),
    ("Ansicht: Gantt", "view.gantt"),
    ("Ansicht: Brainstorming", "view.brainstorm"),
    ("Ansicht: Kanban", "view.kanban"),
    ("Formel einfügen", "node.formulaEdit"),
    ("Tabelle einfügen", "node.tableEdit"),
    ("Bilder einbetten", "file.embedImages"),
    ("Neue Seite", "page.add"),
    ("Nächste Seite", "page.next"),
    ("Vorige Seite", "page.prev"),
    ("Seite löschen", "page.delete"),
    ("Präsentation starten", "view.present"),
    ("Präsentation Ast für Ast", "view.presentTraverse"),
    ("Gliederung schmal", "view.outlineNarrow"),
    ("Gantt: Heute-Linie ein/aus", "view.ganttToday"),
    ("Gantt: Jahr ein/aus", "view.ganttYear"),
    ("Gantt: Kalenderwochen ein/aus", "view.ganttWeeks"),
    ("Gliederung breit", "view.outlineWide"),
    ("Präsentation ab aktueller Folie", "view.presentFrom"),
    ("Folie aus Thema", "slide.add"),
    ("Folien automatisch erstellen", "slide.auto"),
    ("Alle Folien löschen", "slide.clear"),
    ("Folienübersicht", "view.slides"),
    ("Fokus auf Teilbaum", "view.focus"),
    ("Suchen und Ersetzen", "find.replace"),
    ("Nummerierung ein/aus", "style.numbering"),
    ("Bild einfügen", "node.imagePick"),
    ("Kommentar schreiben", "node.commentEdit"),
    ("Callout ein/aus", "node.callout"),
    ("Link zu Punkt", "node.linkPick"),
    ("Format übertragen", "format.painter"),
    ("Format übertragen auf mehrere Ziele", "format.painterMulti"),
    ("Kursiv", "node.italic"),
    ("Unterstrichen", "node.underline"),
    ("Schrift größer", "font.bigger"),
    ("Schrift kleiner", "font.smaller"),
    ("Schrift um 1 pt größer", "font.biggerPt"),
    ("Schrift um 1 pt kleiner", "font.smallerPt"),
    ("Linksbündig", "align.left"),
    ("Zentriert", "align.center"),
    ("Rechtsbündig", "align.right"),
    ("Zeichenformat löschen", "format.clearChar"),
    ("Format kopieren", "format.copy"),
    ("Format einfügen", "format.paste"),
    ("Ganze Map größer", "font.allBigger"),
    ("Ganze Map kleiner", "font.allSmaller"),
    ("Übersichtskarte / Minimap", "view.minimap"),
    ("Zen-Modus (F11)", "view.zen"),
    ("Auswahl zeigen", "view.selection"),
    ("Raster ein/aus", "style.grid"),
    ("Abstand kompakt", "style.spacing.0.7"),
    ("Abstand normal", "style.spacing.1"),
    ("Abstand weit", "style.spacing.1.4"),
    ("Drucken", "file.print"),
    ("Exportieren als Word", "file.export.docx"),
    ("Exportieren als Excel", "file.export.xlsx"),
    ("Exportieren als PowerPoint", "file.export.pptx"),
    ("Exportieren als XMind", "file.export.xmind"),
    ("Exportieren als MindManager", "file.export.mmap"),
    ("Exportieren als JPG", "file.export.jpg"),
    ("AutoSpeichern ein/aus", "file.autosave"),
    ("Datei-Ansicht (Backstage)", "file.backstage"),
    ("Tastenkürzel anzeigen", "help.keys"),
    ("Bedienungshilfe", "help.manual"),
    ("Über Mindfrei", "help.about"),
];

pub fn palette(app: &mut Mindfrei, ctx: &egui::Context) {
    let Some(mut query) = app.palette.take() else { return };
    let k = Tok::of(app.theme());
    let mut run: Option<&'static str> = None;
    let mut close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("pj_palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(screen.center().x - 260.0, screen.top() + 70.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(k.menu_bg).corner_radius(8).inner_margin(10).show(ui, |ui| {
                ui.set_width(520.0);
                let r = ui.add(egui::TextEdit::singleline(&mut query).hint_text(crate::i18n::tr("Befehl suchen …")).desired_width(f32::INFINITY).margin(vec2(8.0, 6.0)));
                if r.lost_focus() && !ui.input(|i| i.key_pressed(Key::Enter)) {
                    close = true;
                } else {
                    r.request_focus();
                }
                let q = query.to_lowercase();
                // gesucht wird in der eingestellten Sprache und auf Deutsch
                let hits: Vec<&(&str, &str)> = COMMANDS
                    .iter()
                    .filter(|(l, _)| {
                        let (de, local) = (l.to_lowercase(), crate::i18n::tr(l).to_lowercase());
                        q.split_whitespace().all(|w| local.contains(w) || de.contains(w))
                    })
                    .take(12)
                    .collect();
                ui.add_space(6.0);
                if hits.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("Kein passender Befehl")).color(k.dim));
                }
                for (i, (label, id)) in hits.iter().enumerate() {
                    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                    if resp.hovered() || i == 0 {
                        ui.painter().rect_filled(rr, 4.0, if i == 0 { k.accent_soft } else { k.hover });
                    }
                    ui.painter().text(pos2(rr.left() + 10.0, rr.center().y), Align2::LEFT_CENTER, crate::i18n::tr(label), FontId::proportional(13.5), k.text);
                    if resp.clicked() {
                        run = Some(id);
                    }
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    run = hits.first().map(|(_, id)| *id);
                }
            });
        });
    if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_egui() {
        close = true;
    }
    if let Some(id) = run {
        app.run(id);
        return;
    }
    if !close {
        app.palette = Some(query);
    }
}
