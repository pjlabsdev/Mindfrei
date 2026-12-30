//! Zuordnung der Knöpfe im Menüband zu Befehlen und Menüs, für „Zu Symbolleiste hinzufügen“.

use super::catalog::everything;
use super::*;
use crate::app::chrome::COMMANDS;

/// Dieselbe Kennung aus der Liste, wenn es sie gibt
fn known(id: &str) -> Option<&'static str> {
    everything().find(|x| *x == id)
}

/// Befehl hinter einem Knopf im Menüband: über seine Beschriftung (deutscher Schlüssel), bei
/// Knöpfen ohne Text über das Symbol. Auswahllisten und Farbfelder haben keinen Befehl.
pub fn command_of(tab: usize, label: &str, icon: Icon) -> Option<&'static str> {
    // Galerien und Felder melden ihre Kennung selbst
    if let Some(id) = label.strip_prefix('=') {
        return known(id);
    }
    if label.is_empty() {
        return Some(match icon {
            Icon::ChangeCase => "menu.case",
            Icon::Highlight => "menu.highlight",
            Icon::TextColor => "menu.fontColor",
            Icon::LineSpacing => "menu.lineSpacing",
            Icon::Sort => "menu.arrange",
            Icon::FontBigger => "font.bigger",
            Icon::FontSmaller => "font.smaller",
            Icon::ClearFormat => "format.clearChar",
            Icon::Bold => "node.bold",
            Icon::Italic => "node.italic",
            Icon::Underline => "node.underline",
            Icon::Strike => "node.strike",
            Icon::Superscript => "format.script.super",
            Icon::Subscript => "format.script.sub",
            Icon::Indent => "node.indent",
            Icon::Outdent => "node.outdent",
            Icon::AlignLeft => "align.left",
            Icon::AlignCenter => "align.center",
            Icon::AlignRight => "align.right",
            Icon::Up => "node.up",
            Icon::Down => "node.down",
            Icon::ZoomIn => "view.zoomIn",
            Icon::ZoomOut => "view.zoomOut",
            Icon::Selection => "view.selection",
            Icon::Level(1) => "view.level.1",
            Icon::Level(2) => "view.level.2",
            Icon::Level(3) => "view.level.3",
            _ => return None,
        });
    }
    // Beschriftung auf großen Knöpfen ist getrennt: „Rück-␤gängig“, „Folie aus␤Thema“
    let plain = label.replace("-\n", "").replace('\n', " ");
    let named = BUTTONS.iter().find(|(l, _)| *l == plain).map(|b| b.1);
    // dort heißen Knöpfe wie andere Befehle („Kopieren“), meinen aber Bild, Blatt oder Tabelle
    let own = match tab {
        ribbon::IM_TAB => Some(PICTURE_BUTTONS),
        ribbon::PP_TAB => Some(PAGE_BUTTONS),
        ribbon::GR_TAB => Some(GRID_BUTTONS),
        ribbon::GA_TAB => Some(GANTT_BUTTONS),
        ribbon::LN_TAB => Some(LINE_BUTTONS),
        ribbon::TB_TAB => Some(SHEET_BUTTONS),
        ribbon::TD_TAB | ribbon::TL_TAB => Some(TABLE_BUTTONS),
        _ => None,
    };
    if let Some(id) = menu_button(tab, &plain, icon) {
        return Some(id);
    }
    if let Some(own) = own {
        return own.iter().find(|(l, _)| *l == plain).map(|b| b.1);
    }
    match (tab, plain.as_str()) {
        // dieselben Wörter, je nach Register ein anderer Befehl
        (3, "Mindmap") => Some("layout.mindmap"),
        (_, "Mindmap") => Some("view.map"),
        _ => named.or_else(|| COMMANDS.iter().find(|c| c.0 == plain).map(|c| c.1)),
    }
}

/// Knöpfe, die ein Menü aufklappen oder deren Beschriftung sich mit der Auswahl ändert
fn menu_button(tab: usize, plain: &str, icon: Icon) -> Option<&'static str> {
    use Icon::*;
    let line = matches!(icon, LineCurve | LineTaper | LineElbow | LineRoundElbow | LineArc | LineStraight);
    Some(match (tab, plain) {
        (0, "Auswählen") => "menu.select",
        (0, "Einfügeoptionen") => "menu.paste",
        (0, "Kopieren als") => "menu.copy",
        (1, "Clipart") => "menu.clipart",
        (1, "Tabelle") => "menu.table",
        (1, "Bild") => "menu.picture",
        (1, "Symbole") => "menu.icons",
        (1, "Kopfzeile") => "menu.header",
        (1, "Fußzeile") => "menu.footer",
        (1, "Seitenzahl") => "menu.pageNumber",
        // Beschriftung je nach Zusammenhang übersetzt: hier zählt das Symbol
        (1, _) if icon == Frame && plain != "Schriftkopf" => "menu.frame",
        (2, "Alle Designs") => "menu.designs",
        (2, "Farben") => "menu.colors",
        (2, "Seitenfarbe") => "menu.background",
        (2, "Als Standard") => "style.default",
        (2, "Wasserzeichen") => "menu.watermark",
        (2, _) if icon == Paper => "view.pageTools",
        (2, _) if matches!(icon, AutoOrient | Portrait | Landscape) => "menu.orientation",
        (2, _) if icon == Zoom100 => "menu.scale",
        (3, _) if icon == LayoutLogic && plain != "Rechts" => "menu.direction",
        (3, "Freie Themen ausrichten") => "menu.alignFree",
        (3, "Abgerundet") => "style.shape.rounded",
        (3, "Rechteck") => "style.shape.rect",
        (3, "Kapsel") => "style.shape.capsule",
        (3, "Nur Text") => "style.shape.plain",
        (3, "Unterstrichen") => "style.shape.underline",
        (3, "Farbige Linien") => "style.coloredLines",
        (3, "Regenbogen") => "style.rainbow",
        (3, _) if line => "menu.line",
        (4, "Sprache") => "menu.language",
        (ribbon::DATA_TAB, "Ansichten") => "menu.views",
        (ribbon::DATA_TAB, "Zitierweise") => "menu.citeStyle",
        (ribbon::DATA_TAB, "Treffer auswählen") => "filter.select",
        (ribbon::DATA_TAB, "Regeln") => "view.rules",
        (ribbon::DATA_TAB, "Hochrechnen") => "dialog.sums",
        (ribbon::DATA_TAB, "Doppelte Punkte") => "review.duplicates",
        (ribbon::DATA_TAB, "Zurück") => "view.back",
        (ribbon::DATA_TAB, "Aus Zotero") => "source.zotero",
        (ribbon::DATA_TAB, "Aus Datei") => "source.import",
        (4, "Barrierefreiheit") => "review.access",
        (4, "Lesetempo") => "menu.speechRate",
        (4, "Vergleichen") => "review.compare",
        (4, "Löschen") => "menu.commentDelete",
        (4, "Schützen") => "menu.protect",
        (4, "Versionen") => "menu.versions",
        (4, "Alle Änderungen") => "menu.allChanges",
        (4, _) if icon == Markup => "menu.markup",
        (5, "Menüband") => "view.ribbon",
        (5, "Papier") => "menu.paperMode",
        (5, "Fenster wechseln") => "menu.windows",
        (5, "Makros") => "menu.macros",
        (ribbon::PT_TAB, "Automatisch") => "menu.branchColor",
        (ribbon::PP_TAB, _) if icon == Paper => "menu.paperSize",
        (ribbon::PP_TAB, _) if icon == Zoom100 => "menu.scale",
        (ribbon::TB_TAB, _) if icon == Frame => "menu.frame",
        (ribbon::TB_TAB, _) if icon == Paper && plain != "Alle Vorlagen" => "menu.sheetPages",
        (ribbon::TB_TAB, "Größe") => "menu.sheetSize",
        (ribbon::PT_TAB, "Form") => "menu.shape",
        (ribbon::PT_TAB, "Motiv") => "menu.motif",
        (ribbon::PT_TAB, "Formkontur") => "menu.border",
        (ribbon::PT_TAB, "Fülleffekt") => "menu.fill",
        (ribbon::PT_TAB, "Formeffekte") => "menu.topicEffects",
        (ribbon::PT_TAB, _) if icon == FormatPane => "dialog.topic",
        (ribbon::PT_TAB, "Größe") => "menu.topicSize",
        (ribbon::PT_TAB, "Astlinie") => "menu.branchLine",
        (ribbon::PT_TAB, "Astfarbe") => "menu.branchColor",
        (ribbon::PT_TAB, "Weitere") => "menu.icons",
        (ribbon::PT_TAB, "Entfernen") => "node.clearIcons",
        _ => return None,
    })
}

/// Knöpfe im Register Bildformat
pub(super) const PICTURE_BUTTONS: &[(&str, &str)] = &[
    ("Bild ändern …", "node.imagePick"),
    ("Korrekturen", "menu.pictureAdjust"),
    ("Farbe", "menu.pictureColor"),
    ("Effekte", "menu.pictureEffects"),
    ("Transparenz", "menu.pictureTransparency"),
    ("Komprimieren", "menu.pictureCompress"),
    ("Alternativtext", "menu.pictureAlt"),
    ("Bildform", "menu.pictureShape"),
    ("Rahmen", "menu.pictureFrame"),
    ("Position", "menu.picturePosition"),
    ("Spiegeln", "menu.pictureFlip"),
    ("Standardgröße", "image.size100"),
    ("Einbetten", "image.embed"),
    ("Speichern unter …", "image.saveAs"),
    ("Kopieren", "image.copy"),
    ("Entfernen", "image.remove"),
    ("Zurücksetzen", "image.reset"),
    ("Schatten", "image.shadow"),
    ("Rechts drehen", "image.rotateRight"),
    ("Links drehen", "image.rotateLeft"),
    ("Zuschneiden", "image.cropEdit"),
];

/// Knöpfe im Register Linienformat; „Löschen“ meint dort die Beziehung, nicht den Punkt
pub(super) const LINE_BUTTONS: &[(&str, &str)] = &[
    ("Form", "menu.relationShape"),
    ("Farbe", "menu.relationColor"),
    ("Stärke", "menu.relationWidth"),
    ("Ansatz", "menu.relationSide"),
    ("Sprung", "menu.relationJump"),
    ("Wegpunkt", "arrow.waypoint"),
    ("Anfang", "arrow.tip.start"),
    ("Ende", "arrow.tip.end"),
    ("In den Vordergrund", "arrow.front"),
    ("In den Hintergrund", "arrow.back"),
    ("Linienform zurücksetzen", "arrow.resetBend"),
    ("Umkehren", "arrow.reverse"),
    ("Löschen", "arrow.delete"),
];

/// Knöpfe im Register Papierformat
pub(super) const PAGE_BUTTONS: &[(&str, &str)] = &[
    ("Seitenränder", "menu.margins"),
    ("Seitenfarbe", "menu.paperColor"),
    ("Farbe drucken", "page.printColor"),
    ("Blattlage", "menu.sheetBehaviour"),
    ("Seitenrand", "page.guide.margin"),
    ("Umbrüche", "page.guide.breaks"),
    ("Blattangabe", "page.guide.info"),
    ("Papierformat schließen", "page.close"),
    ("Hochformat", "paper.portrait"),
    ("Querformat", "paper.landscape"),
    ("Automatisch", "paper.auto"),
];

/// Knöpfe im Register Raster
pub(super) const GRID_BUTTONS: &[(&str, &str)] = &[
    ("Punktraster", "grid.kind.dots"),
    ("Linienraster", "grid.kind.lines"),
    ("Kreuzraster", "grid.kind.crosses"),
    ("Hauptlinien", "menu.gridMajor"),
    ("Rasterfarbe", "menu.gridColor"),
    ("Raster anzeigen", "style.grid"),
    ("Raster drucken", "grid.print"),
    ("Am Raster ausrichten", "style.gridSnap"),
    ("Jetzt ausrichten", "menu.alignGrid"),
    ("Als Standard", "grid.default"),
    ("Zurücksetzen", "grid.reset"),
    ("Raster schließen", "grid.close"),
];

/// Knöpfe im Register Gantt
pub(super) const GANTT_BUTTONS: &[(&str, &str)] = &[
    ("Neue Aufgabe", "view.ganttAddTask"),
    ("Meilenstein", "task.milestone"),
    ("Verknüpfen", "view.ganttLink"),
    ("Verknüpfung lösen", "task.unlink"),
    ("Ganzer Plan", "view.ganttScaleFit"),
    ("Tage", "view.ganttScaleDays"),
    ("Wochen", "view.ganttScaleWeeks"),
    ("Monate", "view.ganttScaleMonths"),
    ("Heute", "view.ganttGoToday"),
    ("Heute-Linie", "view.ganttToday"),
    ("Jahr", "view.ganttYear"),
    ("Kalenderwochen", "view.ganttWeeks"),
    ("„KW“ vor der Wochenzahl", "view.ganttWeekLabel"),
    ("Zeitachse und Balken …", "dialog.gantt"),
    ("Sammelbalken", "view.ganttSummary"),
    ("Kritischer Pfad", "view.ganttCritical"),
    ("Überfälliges rot", "view.ganttOverdue"),
    ("Basisplan", "view.ganttBaseline"),
    ("Plan festhalten", "task.keepPlan"),
    ("Plan löschen", "task.dropPlan"),
    ("Als Tabelle", "file.exportTasks"),
    ("Als PDF oder Bild", "file.exportPage"),
];

/// Knöpfe in den Registern Tabellenentwurf und Tabellenlayout
pub(super) const TABLE_BUTTONS: &[(&str, &str)] = &[
    ("Überschrift", "table.option.header"),
    ("Ergebniszeile", "table.option.total"),
    ("Gebänderte Zeilen", "table.option.bandRows"),
    ("Gebänderte Spalten", "table.option.bandCols"),
    ("Erste Spalte", "table.option.firstCol"),
    ("Letzte Spalte", "table.option.lastCol"),
    ("Weitere", "menu.tableStyles"),
    ("Formatvorlagen", "menu.tableStyles"),
    ("Schattierung", "menu.shading"),
    ("Stiftfarbe", "menu.penColor"),
    ("Rahmen", "menu.borders"),
    ("Auswählen", "menu.tableSelect"),
    ("Gitternetz", "table.gridlines"),
    ("Zellen …", "table.insertCellsDialog"),
    ("Löschen", "menu.tableDelete"),
    ("AutoAnpassen", "menu.tableFit"),
    ("Textrichtung", "table.turn"),
    ("Zellenabstände", "table.margins"),
    ("Rahmen übertragen", "table.draw"),
    ("Eigenschaften", "table.props"),
    ("Stift", "table.draw"),
    ("Radierer", "table.erase"),
    ("Darüber", "table.rowAbove"),
    ("Darunter", "table.rowBelow"),
    ("Links", "table.colLeft"),
    ("Rechts", "table.colRight"),
    ("Zellen verbinden", "table.mergeCells"),
    ("Zellen teilen", "table.splitDialog"),
    ("Tabelle teilen", "table.splitHere"),
    ("Zeilen", "table.distributeRows"),
    ("Spalten", "table.distributeCols"),
    ("Sortieren", "table.sortDialog"),
    ("In Text", "table.toTextDialog"),
    ("Formel", "table.formulaDialog"),
    ("Transponieren", "table.transpose"),
];

/// Knöpfe im Register Schriftkopf
pub(super) const SHEET_BUTTONS: &[(&str, &str)] = &[
    ("Alle Vorlagen", "menu.sheetTemplates"),
    ("Speichern …", "view.sheetSave"),
    ("Verwalten …", "view.sheetManager"),
    ("Heftrand", "titleBlock.filing"),
    ("Feldeinteilung", "titleBlock.zones"),
    ("Anzeigen", "titleBlock.toggle"),
    ("Feld hinzufügen", "titleBlock.fieldAdd"),
    ("Bearbeiten", "titleBlock.fieldEdit"),
    ("Entfernen", "titleBlock.fieldRemove"),
    ("Alle Felder …", "view.sheetFields"),
    ("Nach vorne", "titleBlock.fieldForward"),
    ("Nach hinten", "titleBlock.fieldBack"),
    ("Platzhalter", "menu.placeholder"),
    ("Breite", "menu.fieldWidth"),
    ("Groß", "titleBlock.fieldBig"),
    ("Automatisch", "titleBlock.auto"),
    ("Schriftkopf schließen", "titleBlock.close"),
];

/// Knöpfe, die anders heißen als ihr Befehl in der Befehlssuche
pub(super) const BUTTONS: &[(&str, &str)] = &[
    ("Löschen", "node.delete"),
    ("Zoom", "dialog.zoom"),
    ("100 %", "view.zoom100"),
    ("Ersetzen", "find.replace"),
    ("Unterpunkt", "node.child"),
    ("Nachbarpunkt", "node.sibling"),
    ("Thema davor", "node.before"),
    ("Elternthema", "node.parent"),
    ("Hauptast", "node.main"),
    ("Zum Hauptast", "node.makeMain"),
    ("Freies Thema", "node.floating"),
    ("Beziehung", "arrow.start"),
    ("Umrandung", "node.boundary"),
    ("Zusammenfassung", "node.summary"),
    ("Callout", "node.callout"),
    ("Notiz", "node.note"),
    ("Link", "node.link"),
    ("Aufgabe", "node.taskEdit"),
    ("Tags", "node.tagsEdit"),
    ("Bild", "node.imagePick"),
    ("Kommentar", "node.commentEdit"),
    ("Tabelle", "table.insertDialog"),
    ("Formel", "node.formulaEdit"),
    ("Schriftkopf", "view.titleBlock"),
    ("Neuer Kommentar", "node.commentEdit"),
    ("Auflösen", "comment.resolve"),
    ("Vorheriger", "comment.prev"),
    ("Nächster", "comment.next"),
    ("Alle anzeigen", "view.comments"),
    ("Schützen", "node.lock"),
    ("Überarbeitungen", "view.changes"),
    ("Annehmen", "track.accept"),
    ("Ablehnen", "track.reject"),
    ("Vorherige", "track.prev"),
    ("Nächste", "track.next"),
    ("Seitenzahl", "paper.pageNumber"),
    ("Fußzeile", "paper.footerDefault"),
    ("Kopfzeile", "paper.headerDefault"),
    ("Alle Felder …", "view.sheetFields"),
    ("Rechts", "layout.right"),
    ("Organigramm", "layout.org"),
    ("Freie Lage", "layout.freeMove"),
    ("Nummerierung", "style.numbering"),
    ("Alles größer", "font.allBigger"),
    ("Alles kleiner", "font.allSmaller"),
    ("Kompakt", "style.spacing.0.7"),
    ("Normal", "style.spacing.1"),
    ("Weit", "style.spacing.1.4"),
    ("Raster", "style.grid"),
    ("Papier hell", "view.paperLight"),
    ("Papier dunkel", "view.paperDark"),
    ("Wie die Oberfläche", "view.paperUi"),
    ("Gliederung", "view.outline"),
    ("Gantt", "view.gantt"),
    ("Brainstorming", "view.brainstorm"),
    ("Kanban", "view.kanban"),
    ("Fokus", "view.focus"),
    ("Ast einklappen", "node.fold"),
    ("Alles einklappen", "view.collapseAll"),
    ("Alles ausklappen", "view.expandAll"),
    ("Zen-Modus", "view.zen"),
    ("Menüband minimieren", "view.ribbon"),
    ("Modi wechseln", "view.darkMode"),
    ("Übersichtskarte", "view.minimap"),
    ("Formatleiste", "view.miniBar"),
    ("Eigenschaften", "view.panel"),
    ("Fülleffekte …", "dialog.fillEffects"),
    ("Benutzerdefiniertes Wasserzeichen …", "dialog.watermark"),
    ("Automatisch erstellen", "slide.auto"),
    ("Von Beginn an", "view.present"),
    ("Ab aktueller Folie", "view.presentFrom"),
    ("Ast für Ast", "view.presentTraverse"),
    ("PowerPoint", "file.export.pptx"),
    ("Tastenkürzel", "help.keys"),
    ("Nach Updates", "help.update"),
];
