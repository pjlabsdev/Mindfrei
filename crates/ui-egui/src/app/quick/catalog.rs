//! Alle Befehle mit Namen, Symbol und Register; Zuordnung der Menüband-Knöpfe zu Befehlen.

use super::*;
use crate::app::chrome::COMMANDS;

/// Deutscher Name (Schlüssel der Übersetzung) eines Befehls
pub fn label_of(id: &str) -> Option<&'static str> {
    COMMANDS.iter().find(|c| c.1 == id).map(|c| c.0)
}

/// Name in Symbolleiste, Menü und Listen (übersetzt); kürzer, wo die Befehlssuche mehr erklärt.
pub fn name_of(id: &str) -> &str {
    crate::i18n::tr(match id {
        "file.autosave" => "AutoSpeichern",
        "file.backstage" => "Startseite",
        "view.present" => "Präsentation",
        "file.exportPage" => "Exportieren …",
        _ => match label_of(id) {
            Some(l) => l,
            None => return id,
        },
    })
}

/// Einträge des Menüs „⋯“ (in Word: Automatisch speichern, Neu, Öffnen, Speichern … Wiederholen).
pub const MENU: [&str; 15] = [
    "file.autosave", "file.backstage", "file.new", "file.open", "file.recent", "file.save", "file.quickPrint", "file.print", "file.printPage", "spell.dialog", "edit.undo", "edit.redo", "table.insertDialog", "view.fit", "view.present",
];

/// „Häufig verwendete Befehle“
const POPULAR: &[&str] = &[
    "file.autosave", "file.backstage", "file.new", "file.open", "file.recent", "file.save", "file.saveAs", "file.quickPrint", "file.print", "file.printPage", "file.exportPage", "file.export.pdf", "edit.undo", "edit.redo", "edit.cut", "edit.copy",
    "edit.paste", "edit.pasteSpecial", "format.painter", "node.child", "node.sibling", "node.main", "node.floating", "arrow.start", "node.boundary", "node.summary", "node.note", "node.link", "node.imagePick",
    "table.insertDialog", "node.taskEdit", "node.bold", "node.italic", "node.underline", "font.bigger", "font.smaller", "align.left", "align.center", "align.right", "dialog.font", "dialog.paragraph", "find",
    "find.replace", "spell.dialog", "view.fit", "view.zoom100", "view.collapseAll", "view.expandAll", "view.present", "file.options",
];

/// Auswahl links oben im Fenster („Befehle auswählen“).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Popular,
    NotInRibbon,
    All,
    /// Register „Datei“ oder eines aus dem Menüband (deutscher Name)
    Tab(&'static str),
}

impl Source {
    pub fn all() -> Vec<Source> {
        let mut v = vec![Source::Popular, Source::NotInRibbon, Source::All, Source::Tab("Datei")];
        v.extend(ribbon::TABS.iter().map(|t| Source::Tab(t)));
        v.extend(["Punktformat", "Linienformat"].map(Source::Tab));
        v.extend(["Schriftkopf", "Papierformat", "Bildformat", "Tabellenentwurf", "Tabellenlayout"].map(Source::Tab));
        v
    }

    pub fn label(self) -> String {
        use crate::i18n::{tr, trc, trf};
        match self {
            Source::Popular => tr("Häufig verwendete Befehle").into(),
            Source::NotInRibbon => tr("Befehle nicht im Menüband").into(),
            Source::All => tr("Alle Befehle").into(),
            Source::Tab(t) => trf("Registerkarte „{}“", &[&trc("Register", t)]),
        }
    }

    /// Befehle dieser Auswahl, alphabetisch in der Sprache der Oberfläche.
    pub fn commands(self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = match self {
            Source::Popular => POPULAR.to_vec(),
            Source::NotInRibbon => COMMANDS.iter().map(|c| c.1).filter(|id| tab_of(id).is_none()).collect(),
            Source::All => COMMANDS.iter().map(|c| c.1).collect(),
            Source::Tab(t) => COMMANDS.iter().map(|c| c.1).filter(|id| tab_of(id) == Some(t)).collect(),
        };
        v.sort_by_cached_key(|id| name_of(id).to_lowercase());
        v.dedup();
        v
    }
}

/// Register, in dem der Befehl zuerst zu finden ist; `None` = nicht im Menüband.
pub fn tab_of(id: &str) -> Option<&'static str> {
    let any = |list: &[&str]| list.iter().any(|p| id.starts_with(p));
    Some(match id {
        "view.presentFrom" | "view.present" | "view.presentTraverse" | "view.slides" | "file.export.pptx" => "Folien",
        "view.titleBlock" | "node.tagsEdit" | "node.taskEdit" | "node.before" | "node.parent" | "node.child" | "node.sibling" | "node.main" | "node.makeMain" | "node.floating" | "node.sticky" | "node.boundary" | "node.summary"
        | "node.callout" | "node.note" | "node.link" | "node.linkPick" | "node.linkBoth" | "node.imagePick" | "node.commentEdit" | "node.attachment" | "node.remindEdit" | "node.formulaEdit"
        | "table.insertDialog" | "table.fromTextDialog" | "file.embedImages" | "edit.addMultiple" | "arrow.start" | "paper.headerDefault" | "paper.headerNone" | "paper.footerDefault" | "paper.footerNone" | "paper.pageNumber" | "paper.pageNumberNone" => "Einfügen",
        "words.count" | "view.comments" | "file.versions" | "file.backup" | "file.protect" => "Überprüfen",
        "arrow.front" | "arrow.back" => "Linienformat",
        "node.clearIcons" | "node.shadow" | "dialog.topic" => "Punktformat",
        "layout.balance" | "layout.freeMove" | "node.resetPosition" | "line.reset" | "dialog.mapLook" => "Gestalten",
        "view.paperLight" | "view.paperDark" | "view.paperUi" | "style.bgImage" | "font.allBigger" | "font.allSmaller" | "style.numbering" | "style.grid" => "Format",
        "view.collapseAll" | "view.expandAll" | "node.fold" | "node.up" | "node.down" | "node.indent" | "node.outdent" | "node.bold" | "node.italic" | "node.underline" | "node.strike" | "node.lock" | "node.delete" | "node.moveTop"
        | "node.moveBottom" | "node.copyInto" | "node.split" | "node.merge" | "font.bigger" | "font.smaller" | "format.painter" | "format.painterMulti" | "format.clearChar" | "dialog.font" | "dialog.paragraph"
        | "find" | "find.replace" => "Start",
        "view.sheetManager" | "view.sheetFields" | "view.sheetSave" | "view.sheetImport" | "view.sheetExport" => "Schriftkopf",
        "view.map" | "view.outline" | "view.gantt" | "view.brainstorm" | "view.kanban" | "view.focus" | "view.zen" | "view.ribbon" | "view.darkMode" | "view.minimap" | "view.panel" | "view.ganttToday"
        | "view.ganttYear" | "view.ganttWeeks" | "view.ganttWeekLabel" | "view.zoom100" | "view.fit" | "view.selection" | "view.zoomIn" | "view.zoomOut" | "dialog.zoom" => "Ansicht",
        "edit.duplicate" | "edit.cut" | "edit.copy" | "edit.paste" | "edit.pasteSpecial" | "edit.undo" | "edit.redo" | "edit.selectAll" => "Start",
        "file.autosave" => return None,
        "help.manual" | "help.keys" | "help.about" | "help.update" => "Hilfe",
        "view.pageTools" | "view.gridSettings" | "style.gridSnap" => "Papierformat",
        "table.draw" => "Tabellenentwurf",
        _ if any(&["slide."]) => "Folien",
        _ if any(&["macro."]) => "Ansicht",
        _ if any(&["table."]) => "Tabellenlayout",
        _ if any(&["grid."]) => "Papierformat",
        _ if any(&["image."]) => "Bildformat",
        _ if any(&["paper.tb.", "paper.frame."]) => "Schriftkopf",
        _ if any(&["paper.", "design.", "style.spacing."]) => "Format",
        _ if any(&["layout.", "direction."]) => "Gestalten",
        _ if any(&["node.shape."]) => "Punktformat",
        _ if any(&["spell.", "comment."]) => "Überprüfen",
        _ if any(&["select.", "align.", "format.script."]) => "Start",
        _ if any(&["file."]) => "Datei",
        _ if any(&["tags."]) => "Einfügen",
        _ => return None,
    })
}

/// Symbol eines Befehls in der Symbolleiste und in den Listen.
pub fn icon_of(id: &str) -> Icon {
    let starts = |p: &str| id.starts_with(p);
    match id {
        "file.autosave" | "file.save" | "file.saveAs" | "file.backup" => Icon::Save,
        "file.backstage" => Icon::Home,
        "file.new" | "file.newPage" | "page.add" => Icon::New,
        "file.open" => Icon::Open,
        "file.recent" => Icon::Recent,
        "file.print" | "file.printPage" => Icon::Print,
        "file.quickPrint" => Icon::QuickPrint,
        "view.paperLight" => Icon::PaperLight,
        "file.options" => Icon::Settings,
        "file.import" | "file.importFolder" | "file.merge" | "file.mergePages" | "view.sheetImport" => Icon::Import,
        "file.embedImages" => Icon::Embed,
        "file.versions" => Icon::Compare,
        "file.protect" => Icon::Protect,
        "words.count" => Icon::WordCount,
        "view.comments" => Icon::CommentsShow,
        "comment.next" => Icon::CommentNext,
        "comment.prev" => Icon::CommentPrev,
        "comment.delete" | "comment.deleteTopic" | "comment.deleteAll" => Icon::CommentDelete,
        "paper.headerDefault" | "paper.headerNone" => Icon::HeaderLine,
        "paper.footerDefault" | "paper.footerNone" => Icon::FooterLine,
        "paper.pageNumber" | "paper.pageNumberNone" => Icon::PageNumber,
        "node.child" | "node.parent" => Icon::Child,
        "node.sibling" | "node.before" => Icon::Sibling,
        "node.main" => Icon::MainBranch,
        "node.makeMain" => Icon::ToMainBranch,
        "node.edit" => Icon::Edit,
        "node.delete" | "page.delete" | "slide.clear" | "node.clearIcons" => Icon::Delete,
        "node.up" | "node.moveTop" => Icon::Up,
        "node.down" | "node.moveBottom" => Icon::Down,
        "node.indent" => Icon::Indent,
        "node.outdent" => Icon::Outdent,
        "node.split" | "node.merge" => Icon::Child,
        "view.presentTraverse" => Icon::Traverse,
        "slide.auto" => Icon::AutoSlides,
        "node.home" => Icon::Focus,
        "node.fold" => Icon::Fold,
        "node.bold" => Icon::Bold,
        "node.italic" => Icon::Italic,
        "node.underline" => Icon::Underline,
        "node.strike" => Icon::Strike,
        "node.note" => Icon::Note,
        "node.link" | "node.linkPick" | "node.linkBoth" | "node.attachment" => Icon::Link,
        "node.floating" | "node.shadow" | "layout.freeMove" => Icon::Floating,
        "node.sticky" => Icon::Note,
        "node.lock" => Icon::Lock,
        "node.copyInto" | "edit.copy" | "format.copy" => Icon::Copy,
        "node.boundary" => Icon::Boundary,
        "node.summary" => Icon::Summary,
        "node.callout" => Icon::Callout,
        "node.taskEdit" | "task.milestone" | "node.remindEdit" => Icon::Task,
        "task.unlink" | "task.keepPlan" | "task.dropPlan" => Icon::Gantt,
        "node.tagsEdit" | "tags.manage" | "tags.groupsEdit" => Icon::Tag,
        "node.imagePick" | "style.bgImage" => Icon::Image,
        "node.commentEdit" => Icon::Comment,
        "node.formulaEdit" => Icon::Formula,
        "table.draw" | "node.tableEdit" => Icon::TableDraw,
        "table.erase" => Icon::Eraser,
        "table.rowAbove" => Icon::RowAbove,
        "table.rowBelow" => Icon::RowBelow,
        "table.colLeft" => Icon::ColLeft,
        "table.colRight" => Icon::ColRight,
        "table.deleteRows" => Icon::RowsDelete,
        "table.deleteCols" => Icon::ColsDelete,
        "table.deleteTable" => Icon::TableDelete,
        "table.deleteCellsDialog" => Icon::CellsDelete,
        "table.insertCellsDialog" => Icon::CellsInsert,
        "table.gridlines" => Icon::TableGrid,
        "table.turn" => Icon::TextTurn,
        "table.margins" => Icon::CellMargins,
        "table.mergeCells" => Icon::CellMerge,
        "table.splitDialog" => Icon::CellSplit,
        "table.splitHere" => Icon::TableSplit,
        "table.distributeRows" => Icon::RowsEven,
        "table.distributeCols" => Icon::ColsEven,
        "table.transpose" => Icon::Transpose,
        "table.sortDialog" => Icon::Sort,
        "table.formulaDialog" => Icon::Fx,
        "table.toTextDialog" => Icon::TableText,
        "table.props" => Icon::TableProps,
        "arrow.start" => Icon::Relation,
        "arrow.front" => Icon::LineFront,
        "arrow.back" => Icon::LineBack,
        "edit.cut" => Icon::Cut,
        "edit.paste" | "edit.pasteSpecial" | "format.paste" => Icon::Paste,
        "edit.duplicate" => Icon::Duplicate,
        "edit.undo" => Icon::Undo,
        "edit.redo" => Icon::Redo,
        "edit.addMultiple" => Icon::Plus,
        "edit.selectAll" | "view.selection" => Icon::Selection,
        "find" | "find.next" | "find.prev" => Icon::Search,
        "find.replace" => Icon::Replace,
        "format.painter" | "format.painterMulti" => Icon::Brush,
        "format.clearChar" => Icon::ClearFormat,
        "font.bigger" | "font.biggerPt" | "font.allBigger" => Icon::FontBigger,
        "font.smaller" | "font.smallerPt" | "font.allSmaller" => Icon::FontSmaller,
        "dialog.font" => Icon::TextColor,
        "dialog.paragraph" => Icon::Spacing,
        "dialog.topic" => Icon::ShapeRounded,
        "dialog.mapLook" => Icon::LineCurve,
        "dialog.zoom" => Icon::Zoom,
        "view.zoom100" => Icon::Zoom100,
        "align.left" => Icon::AlignLeft,
        "align.center" => Icon::AlignCenter,
        "align.right" => Icon::AlignRight,
        "layout.mindmap" | "view.map" => Icon::LayoutMind,
        "layout.org" => Icon::LayoutOrg,
        "layout.balance" => Icon::Balance,
        "node.resetPosition" => Icon::ResetPos,
        "line.reset" => Icon::ResetLine,
        "style.grid" | "view.gridSettings" => Icon::Grid,
        "style.gridSnap" | "grid.align" | "grid.alignAll" => Icon::SnapGrid,
        "image.cropEdit" => Icon::Crop,
        "image.rotateRight" => Icon::RotateRight,
        "image.rotateLeft" => Icon::RotateLeft,
        "image.flipH" | "image.flipV" => Icon::Flip,
        "image.shadow" => Icon::Floating,
        "image.reset" => Icon::ClearFormat,
        "image.compress" => Icon::Compress,
        "image.copy" => Icon::Copy,
        "image.saveAs" => Icon::Save,
        "image.remove" => Icon::Delete,
        "style.numbering" => Icon::Numbering,
        "view.fit" => Icon::Fit,
        "view.zoomIn" => Icon::ZoomIn,
        "view.zoomOut" => Icon::ZoomOut,
        "view.collapseAll" => Icon::CollapseAll,
        "view.expandAll" => Icon::ExpandAll,
        "view.panel" | "view.paperUi" => Icon::Panel,
        "view.slides" => Icon::SlideSorter,
        "view.ribbon" => Icon::Ribbon,
        "view.outline" | "view.outlineNarrow" | "view.outlineWide" => Icon::Outline,
        "view.sheetFields" => Icon::Fields,
        "view.brainstorm" => Icon::Brainstorm,
        "view.kanban" => Icon::Kanban,
        "view.present" => Icon::Present,
        "view.presentFrom" => Icon::PresentHere,
        "view.focus" => Icon::Focus,
        "view.zen" => Icon::Zen,
        "view.minimap" => Icon::Minimap,
        "slide.add" => Icon::Plus,
        "help.keys" => Icon::Keyboard,
        "help.manual" => Icon::Manual,
        "macro.manage" => Icon::Macro,
        "macro.record" => Icon::MacroRecord,
        "help.about" => Icon::Info,
        "help.update" => Icon::Update,
        "page.next" => Icon::Next,
        "page.prev" => Icon::Back,
        "paper.portrait" => Icon::Portrait,
        "paper.landscape" => Icon::Landscape,
        "quick.customize" => Icon::Settings,
        "view.titleBlock" => Icon::Edit,
        _ if starts("view.gantt") => Icon::Gantt,
        _ if starts("kanban.sort") => Icon::Sort,
        _ if starts("file.export") || id == "view.sheetExport" => Icon::Export,
        _ if starts("select.") => Icon::Selection,
        _ if starts("spell.") => Icon::Spelling,
        "format.script.sub" => Icon::Subscript,
        _ if starts("format.script.") => Icon::Superscript,
        _ if starts("node.shape.") => Icon::ShapeRounded,
        _ if starts("layout.") || starts("direction.") => Icon::LayoutLogic,
        _ if starts("design.") => Icon::Design,
        _ if starts("style.spacing.") => Icon::Spacing,
        _ if starts("image.") => Icon::Image,
        _ if starts("table.") => Icon::Table,
        _ if starts("paper.") || starts("view.sheet") || id == "view.pageTools" => Icon::Paper,
        _ if starts("view.ui") || starts("view.paper") || id == "view.darkMode" => Icon::Moon,
        _ => Icon::Command,
    }
}

/// Befehl hinter einem Knopf im Menüband: über seine Beschriftung (deutscher Schlüssel), bei
/// Knöpfen ohne Text über das Symbol. Auswahllisten und Farbfelder haben keinen Befehl.
pub fn command_of(tab: usize, label: &str, icon: Icon) -> Option<&'static str> {
    if label.is_empty() {
        return Some(match icon {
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
            Icon::Fold => "node.fold",
            Icon::CollapseAll => "view.collapseAll",
            Icon::ExpandAll => "view.expandAll",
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
        ribbon::LN_TAB => Some(LINE_BUTTONS),
        ribbon::TD_TAB | ribbon::TL_TAB => Some(TABLE_BUTTONS),
        _ => None,
    };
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

/// Knöpfe im Register Bildformat
pub(super) const PICTURE_BUTTONS: &[(&str, &str)] = &[
    ("Bild ändern …", "node.imagePick"),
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
pub(super) const LINE_BUTTONS: &[(&str, &str)] = &[("In den Vordergrund", "arrow.front"), ("In den Hintergrund", "arrow.back")];

/// Knöpfe im Register Papierformat
pub(super) const PAGE_BUTTONS: &[(&str, &str)] = &[
    ("Hochformat", "paper.portrait"),
    ("Querformat", "paper.landscape"),
    ("Automatisch", "paper.auto"),
    ("Raster einstellen", "view.gridSettings"),
    ("Raster", "style.grid"),
];

/// Knöpfe in den Registern Tabellenentwurf und Tabellenlayout
pub(super) const TABLE_BUTTONS: &[(&str, &str)] = &[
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

/// Knöpfe, die anders heißen als ihr Befehl in der Befehlssuche
pub(super) const BUTTONS: &[(&str, &str)] = &[
    ("Löschen", "node.delete"),
    ("Zoom", "dialog.zoom"),
    ("100 %", "view.zoom100"),
    ("Sperren", "node.lock"),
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
    ("Vorheriger", "comment.prev"),
    ("Nächster", "comment.next"),
    ("Schützen", "node.lock"),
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
    ("Präsentation", "view.present"),
    ("Zen-Modus", "view.zen"),
    ("Menüband minimieren", "view.ribbon"),
    ("Modi wechseln", "view.darkMode"),
    ("Übersichtskarte", "view.minimap"),
    ("Eigenschaften", "view.panel"),
    ("Heute-Linie", "view.ganttToday"),
    ("Jahr", "view.ganttYear"),
    ("Wochen", "view.ganttWeeks"),
    ("„KW“ vor der Wochenzahl", "view.ganttWeekLabel"),
    ("Automatisch erstellen", "slide.auto"),
    ("Von Beginn an", "view.present"),
    ("Ab aktueller Folie", "view.presentFrom"),
    ("Ast für Ast", "view.presentTraverse"),
    ("PowerPoint", "file.export.pptx"),
    ("Vorlagen", "file.newPage"),
    ("Tastenkürzel", "help.keys"),
    ("Nach Updates", "help.update"),
];
