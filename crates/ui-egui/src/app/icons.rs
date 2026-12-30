//! Symbole der Oberfläche (Menüband, Titelleiste, Datei-Seite).
//!
//! Die Symboldateien (`assets/ui-icons`) sind eigene Zeichnungen im Stil von Word: dünner Umriss in
//! der Textfarbe (`currentColor`), sparsame Akzente (Blau, Orange, Grün, Violett, Rot). Jedes Symbol
//! ist dem Befehl zugeordnet, der dasselbe tut (`svg_name`). `svg.rs` rastert sie in genau der
//! Bildschirmgröße mit Strichen von einem Punkt und speichert sie zwischen. Ohne Symboldatei
//! (Vorschau von Punktform und Linienart, Mindmap-Befehle wie Unterpunkt, Hauptast, Beziehung,
//! Umrandung – dort findet pj die eigenen verständlicher) und auf wasm zeichnen eigene Vektor-Icons
//! auf einem 16×16-Raster (Technik nach GridCraft, MIT/Apache-2.0).

use egui::epaint::{PathShape, PathStroke};
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};

mod own;
mod own_insert;
mod own_format;
mod own_table;
mod own_picture;
use own::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Underline,
    Strike,
    AlignLeft,
    AlignCenter,
    AlignRight,
    ClearFormat,
    Highlight,
    Settings,
    New,
    Open,
    Save,
    Export,
    Child,
    Sibling,
    SiblingBefore,
    MainBranch,
    ToMainBranch,
    Edit,
    Delete,
    Undo,
    Redo,
    Up,
    Down,
    Fold,
    Bold,
    Note,
    Link,
    LayoutMind,
    LayoutLogic,
    LayoutOrg,
    Fit,
    ZoomIn,
    ZoomOut,
    Zoom100,
    CollapseAll,
    ExpandAll,
    Panel,
    /// zwei Fenster hintereinander
    Windows,
    Ribbon,
    Search,
    Next,
    Previous,
    Keyboard,
    Info,
    Manual,
    Macro,
    MacroRecord,
    MacroStop,
    Marker,
    Back,
    Home,
    Close,
    Chevron,
    More,
    Plus,
    Minus,
    Share,
    Sun,
    Moon,
    /// Sonne oder Mond, je nachdem wie die Oberfläche gerade ist (siehe [`set_modes`])
    UiMode,
    Command,
    Lock,
    Paste,
    Cut,
    Copy,
    Duplicate,
    Floating,
    Relation,
    Boundary,
    Summary,
    Task,
    Tag,
    Smiley,
    ShapeUnderline,
    ShapeRounded,
    ShapeRect,
    ShapeCapsule,
    ShapePlain,
    LineCurve,
    LineTaper,
    LineElbow,
    LineStraight,
    LineRoundElbow,
    LineArc,
    Spelling,
    Numbering,
    Rainbow,
    Outline,
    Gantt,
    Shadow,
    Present,
    Focus,
    Sort,
    Replace,
    Import,
    Balance,
    /// Ebene 1 bis 3
    Level(u8),
    Image,
    Comment,
    Callout,
    Brush,
    Italic,
    FontBigger,
    FontSmaller,
    /// x² wie Hochgestellt in Word
    Superscript,
    /// x₂ wie Tiefgestellt in Word
    Subscript,
    /// Einzug vergrößern bzw. verkleinern
    Indent,
    Outdent,
    LineSpacing,
    Zoom,
    /// Register Überprüfen, Kopf- und Fußzeile, Wasserzeichen: wie in Word
    Watermark,
    HeaderLine,
    FooterLine,
    PageNumber,
    Language,
    WordCount,
    ReadAloud,
    SpeechRate,
    Eyedropper,
    InspectDoc,
    CompareMaps,
    OthersChanges,
    Accessibility,
    Synonyms,
    Filter,
    FilterSelect,
    FilterClear,
    Views,
    ViewSave,
    Rules,
    Sum,
    Value,
    Series,
    Duplicates,
    Backlinks,
    LinkBack,
    Sources,
    SourceAdd,
    CiteStyle,
    Bibliography,
    Zotero,
    Screenshot,
    /// zuletzt geöffnete Mindmaps: Uhr
    Recent,
    Favorite,
    FavoriteOn,
    CommentDelete,
    CommentPrev,
    CommentNext,
    CommentsShow,
    CommentReply,
    CommentResolve,
    CommentFilter,
    TrackChanges,
    ChangeAccept,
    ChangeReject,
    ChangePrev,
    ChangeNext,
    ReviewPane,
    Markup,
    Compare,
    PaperLight,
    PaperDark,
    /// helles oder dunkles Blatt, je nachdem wie das Papier gerade ist (siehe [`set_modes`])
    PaperMode,
    TextColor,
    Spacing,
    SpacingTight,
    SpacingWide,
    Grid,
    Zen,
    Selection,
    Print,
    QuickPrint,
    Formula,
    Table,
    Clipart,
    /// Bild am Punkt eines Designs
    Motif,
    Brainstorm,
    Kanban,
    Embed,
    Update,
    Paper,
    Portrait,
    Landscape,
    ChangeCase,
    /// Tabellen: Griff, Zeichnen, Struktur und Layout
    MoveAll,
    Eraser,
    TableDelete,
    RowAbove,
    RowBelow,
    ColLeft,
    ColRight,
    CellMerge,
    CellSplit,
    TableSplit,
    TableFit,
    RowsEven,
    ColsEven,
    TextTurn,
    CellMargins,
    TableText,
    Shading,
    Borders,
    /// Text in der Zelle: waagrecht und senkrecht je 0 (links/oben) bis 2 (rechts/unten)
    CellAlign(u8, u8),
    Crop,
    RotateRight,
    RotateLeft,
    Flip,
    Brightness,
    Effects,
    Transparency,
    Compress,
    AltText,
    PicturePos,
    /// eigene Symbole für Befehle, die sich vorher eins geteilt haben
    AutoColor,
    AutoSlides,
    BorderBrush,
    CellsDelete,
    CellsInsert,
    ColsDelete,
    RowsDelete,
    Design,
    Fields,
    Frame,
    Fx,
    LineBack,
    LineFront,
    LineSwap,
    Margins,
    MiniBar,
    MiniBarFold,
    Minimap,
    PictureColor,
    Placeholder,
    PresentHere,
    Protect,
    ResetLine,
    ResetPos,
    SlideSorter,
    AlignFree,
    SnapGrid,
    TaskAdd,
    Milestone,
    TaskLink,
    TaskUnlink,
    ScaleFit,
    ScaleDays,
    ScaleWeeks,
    ScaleMonths,
    GoToday,
    PlanKeep,
    PlanDrop,
    ExportTable,
    ExportChart,
    GridDots,
    GridCrosses,
    GridMajor,
    GridAnchor,
    TableDraw,
    TableGrid,
    TableProps,
    ThemeColors,
    MoreColors,
    FillEffects,
    TopicSize,
    FormatPane,
    Transpose,
    Traverse,
    AutoOrient,
    PenColor,
    ColoredLines,
    /// Orte auf der Seite Speichern unter
    Computer,
    Cloud,
    Folder,
    FolderNew,
    FolderUp,
}

struct G<'a> {
    p: &'a Painter,
    r: Rect,
    s: f32,
}

impl G<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.r.left() + x * self.s, self.r.top() + y * self.s)
    }
    fn w(&self, w: f32) -> f32 {
        // rund 1 Punkt bei den üblichen Größen (20 und 30), wie die Symboldateien
        w * 0.85 * (self.s / 2.0).max(1.0)
    }
    fn line(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::line(v, PathStroke::new(self.w(w), c)));
    }
    fn closed(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::closed_line(v, PathStroke::new(self.w(w), c)));
    }
    fn fill(&self, pts: &[(f32, f32)], c: Color32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::convex_polygon(v, c, Stroke::NONE));
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        let rr = Rect::from_min_size(self.pt(x, y), vec2(w, h) * self.s);
        if let Some(f) = fill {
            self.p.rect_filled(rr, r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.rect_stroke(rr, r * self.s, Stroke::new(self.w(1.1), c), egui::StrokeKind::Inside);
        }
    }
    fn circle(&self, x: f32, y: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        if let Some(f) = fill {
            self.p.circle_filled(self.pt(x, y), r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.circle_stroke(self.pt(x, y), r * self.s, Stroke::new(self.w(1.1), c));
        }
    }
    /// Kubische Kurve zwischen zwei Punkten, horizontal angesetzt – wie eine Mindmap-Kante.
    fn branch(&self, a: (f32, f32), b: (f32, f32), c: Color32, w: f32) {
        let mx = (a.0 + b.0) / 2.0;
        let pts = [self.pt(a.0, a.1), self.pt(mx, a.1), self.pt(mx, b.1), self.pt(b.0, b.1)];
        self.p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            pts,
            false,
            Color32::TRANSPARENT,
            Stroke::new(self.w(w), c),
        ));
    }
}

thread_local! {
    /// Oberfläche dunkel, Papier dunkel
    static MODES: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
}

/// Merkt sich vor jedem Bild, was gerade dunkel ist; danach richten sich [`Icon::UiMode`] und
/// [`Icon::PaperMode`] überall, wo sie stehen (Menüband, Titelleiste, Schnellzugriff, Suche).
pub fn set_modes(ui_dark: bool, paper_dark: bool) {
    MODES.set((ui_dark, paper_dark));
}

/// Das Symbol, das jetzt zu sehen ist: Umschalter zeigen den aktiven Zustand.
pub fn current(icon: Icon) -> Icon {
    match (icon, MODES.get()) {
        (Icon::UiMode, (false, _)) => Icon::Sun,
        (Icon::UiMode, (true, _)) => Icon::Moon,
        (Icon::PaperMode, (_, false)) => Icon::PaperLight,
        (Icon::PaperMode, (_, true)) => Icon::PaperDark,
        _ => icon,
    }
}

/// Zeichnet `icon` in `rect`. `accent` färbt den hervorgehobenen Teil.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32, accent: Color32) {
    let icon = current(icon);
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(side, side));
    if letters::paint(p, r, icon, c) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if svg::paint(p, r, icon, c, accent) {
        return;
    }
    // Akzent wie in den Symboldateien, damit eigene Zeichnungen daneben gleich aussehen
    let accent = if c == accent {
        accent
    } else if u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 3 * 128 {
        Color32::from_rgb(0x6F, 0xB3, 0xF2)
    } else {
        Color32::from_rgb(0x1E, 0x6F, 0xD9)
    };
    paint_own(p, r, icon, c, accent);
}

/// Name der Symboldatei in `assets/ui-icons`, die dem Word-Befehl entspricht.
pub(super) fn svg_name(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Underline => "underline",
        Icon::Strike => "strike",
        Icon::AlignLeft => "alignLeft",
        Icon::AlignCenter => "alignCenter",
        Icon::AlignRight => "alignRight",
        Icon::ClearFormat => "clear",
        Icon::Highlight => "highlight",
        Icon::Settings => "options",
        Icon::New => "blankPage",
        Icon::Open => "open",
        Icon::Save => "save",
        Icon::Export => "export",
        Icon::Edit => "pencil",
        Icon::Delete => "reject",
        Icon::Undo => "undo",
        Icon::Redo => "redo",
        Icon::Up => "outlineUp",
        Icon::Down => "outlineDown",
        Icon::Fold => "outlineCollapse",
        Icon::Bold => "bold",
        Icon::Note => "addNote",
        Icon::Link => "link",
        Icon::LayoutMind => "smartArt",
        Icon::LayoutLogic => "multilevel",
        Icon::LayoutOrg => "smartArtLayouts",
        Icon::Fit => "onePage",
        Icon::ZoomIn => "zoomIn",
        Icon::ZoomOut => "zoomOut",
        Icon::Zoom100 => "zoom100",
        Icon::CollapseAll => "outlineCollapse",
        Icon::ExpandAll => "outlineExpand",
        Icon::Panel => "navPane",
        Icon::Ribbon => "chevronUp",
        Icon::Search => "find",
        Icon::Next => "chevronRight",
        Icon::Previous => "chevronLeft",
        Icon::Keyboard => "keyboard",
        Icon::Info => "info",
        Icon::Manual => "help",
        Icon::Macro => "macros",
        Icon::MacroRecord => "macroRecord",
        Icon::MacroStop => "macroStop",
        Icon::Marker => "pageColor",
        Icon::Back => "railBack",
        Icon::Home => "railHome",
        Icon::Close => "close",
        Icon::Chevron => "chevronDown",
        Icon::More => "more",
        Icon::Plus => "plus",
        Icon::Minus => "minus",
        Icon::Share => "share",
        Icon::Sun => "lightMode",
        Icon::Moon => "darkMode",
        Icon::Command => "commandSearch",
        Icon::Lock => "lock",
        Icon::Paste => "paste",
        Icon::Cut => "cut",
        Icon::Copy => "copy",
        Icon::Duplicate => "duplicate",
        Icon::Task => "ccCheckBox",
        Icon::Tag => "labels",
        Icon::Smiley => "symbol",
        Icon::Numbering => "numbering",
        Icon::Rainbow => "rainbow",
        Icon::Outline => "outline",
        Icon::Gantt => "gantt",
        Icon::Shadow => "shapeEffects",
        Icon::Present => "replayPlay",
        Icon::Focus => "focus",
        Icon::Sort => "sort",
        Icon::Replace => "replace",
        Icon::Import => "object",
        Icon::Balance => "balance",
        Icon::Level(1) => "level1",
        Icon::Level(2) => "level2",
        Icon::Level(_) => "level3",
        Icon::Image => "picture",
        Icon::Comment => "newComment",
        Icon::Brush => "painter",
        Icon::Italic => "italic",
        Icon::FontBigger => "grow",
        Icon::FontSmaller => "shrink",
        Icon::TextColor => "fontcolor",
        Icon::Spacing => "paraSpacing",
        Icon::SpacingTight => "spacingTight",
        Icon::SpacingWide => "spacingWide",
        Icon::Grid => "gridlines",
        Icon::Zen => "immersive",
        Icon::Selection => "select",
        Icon::Print => "print",
        Icon::QuickPrint => "quickPrint",
        Icon::Formula => "equation",
        Icon::Table => "table",
        Icon::Clipart => "icons",
        Icon::Motif => "motif",
        Icon::Brainstorm => "brainstorm",
        Icon::Kanban => "columns",
        Icon::Embed => "onlinePicture",
        Icon::Update => "update",
        Icon::Paper => "size",
        Icon::Portrait => "portrait",
        Icon::Landscape => "landscape",
        Icon::ChangeCase => "case",
        Icon::Superscript => "superscript",
        Icon::Subscript => "subscript",
        Icon::Indent => "indent",
        Icon::Outdent => "outdent",
        Icon::LineSpacing => "lineSpacing",
        Icon::Zoom => "zoom",
        Icon::Spelling => "spelling",
        Icon::Watermark => "watermark",
        Icon::HeaderLine => "header",
        Icon::FooterLine => "footer",
        Icon::PageNumber => "pageNumber",
        Icon::Language => "language",
        Icon::WordCount => "wordCount",
        Icon::ReadAloud => "readAloud",
        Icon::SpeechRate => "speechRate",
        Icon::Eyedropper => "eyedropper",
        Icon::InspectDoc => "inspectDoc",
        Icon::CompareMaps => "compareMaps",
        Icon::OthersChanges => "othersChanges",
        Icon::Accessibility => "accessibility",
        Icon::Synonyms => "synonyms",
        Icon::Filter => "filter",
        Icon::FilterSelect => "filterSelect",
        Icon::FilterClear => "filterClear",
        Icon::Views => "views",
        Icon::ViewSave => "viewSave",
        Icon::Rules => "rules",
        Icon::Sum => "sum",
        Icon::Value => "value",
        Icon::Series => "series",
        Icon::Duplicates => "duplicates",
        Icon::Backlinks => "backlinks",
        Icon::LinkBack => "linkBack",
        Icon::Sources => "sources",
        Icon::SourceAdd => "sourceAdd",
        Icon::CiteStyle => "citeStyle",
        Icon::Bibliography => "bibliography",
        Icon::Zotero => "zotero",
        Icon::Screenshot => "screenshot",
        Icon::Recent => "recent",
        Icon::Favorite => "favorite",
        Icon::FavoriteOn => "favoriteOn",
        Icon::CommentDelete => "deleteComment",
        Icon::CommentPrev => "prevComment",
        Icon::CommentNext => "nextComment",
        Icon::TrackChanges => "trackChanges",
        Icon::ChangeAccept => "acceptChange",
        Icon::ChangeReject => "rejectChange",
        Icon::ChangePrev => "prevChange",
        Icon::ChangeNext => "nextChange",
        Icon::ReviewPane => "reviewPane",
        Icon::Markup => "markup",
        Icon::CommentsShow => "showComments",
        Icon::CommentReply => "replyComment",
        Icon::CommentResolve => "resolveComment",
        Icon::CommentFilter => "filterComments",
        Icon::Compare => "compare",
        Icon::PaperLight => "paperLight",
        Icon::PaperDark => "paperDark",
        Icon::AutoColor => "autoColor",
        Icon::AutoSlides => "autoSlides",
        Icon::BorderBrush => "borderPainter",
        Icon::CellsDelete => "cellsDelete",
        Icon::CellsInsert => "cellsInsert",
        Icon::ColsDelete => "colsDelete",
        Icon::RowsDelete => "rowsDelete",
        Icon::Design => "design",
        Icon::Fields => "fields",
        Icon::Frame => "sheetFrame",
        Icon::Fx => "fx",
        Icon::LineBack => "lineBack",
        Icon::LineFront => "lineFront",
        Icon::LineSwap => "lineSwap",
        Icon::Margins => "margins",
        Icon::MiniBar => "miniBar",
        Icon::MiniBarFold => "miniBarFold",
        Icon::Minimap => "minimap",
        Icon::PictureColor => "pictureColor",
        Icon::Placeholder => "placeholder",
        Icon::PresentHere => "presentHere",
        Icon::Protect => "protect",
        Icon::ResetLine => "resetLine",
        Icon::ResetPos => "resetPos",
        Icon::SlideSorter => "slideSorter",
        Icon::AlignFree => "alignFree",
        Icon::SnapGrid => "snapGrid",
        Icon::TaskAdd => "taskAdd",
        Icon::Milestone => "milestone",
        Icon::TaskLink => "taskLink",
        Icon::TaskUnlink => "taskUnlink",
        Icon::ScaleFit => "scaleFit",
        Icon::ScaleDays => "scaleDays",
        Icon::ScaleWeeks => "scaleWeeks",
        Icon::ScaleMonths => "scaleMonths",
        Icon::GoToday => "goToday",
        Icon::PlanKeep => "planKeep",
        Icon::PlanDrop => "planDrop",
        Icon::ExportTable => "exportTable",
        Icon::ExportChart => "exportChart",
        Icon::GridDots => "gridDots",
        Icon::GridCrosses => "gridCrosses",
        Icon::GridMajor => "gridMajor",
        Icon::GridAnchor => "gridAnchor",
        Icon::TableDraw => "tableDraw",
        Icon::TableGrid => "tableGrid",
        Icon::TableProps => "tableProps",
        Icon::ThemeColors => "themeColors",
        Icon::MoreColors => "moreColors",
        Icon::FillEffects => "fillEffects",
        Icon::TopicSize => "shapeSize",
        Icon::FormatPane => "formatPane",
        Icon::Transpose => "transpose",
        Icon::Traverse => "traverse",
        Icon::AutoOrient => "orientation",
        Icon::PenColor => "penColor",
        Icon::ColoredLines => "coloredLines",
        Icon::Computer => "computer",
        Icon::Cloud => "cloud",
        Icon::Folder => "folder",
        Icon::FolderNew => "folderNew",
        Icon::FolderUp => "folderUp",
        Icon::Eraser => "eraser",
        Icon::TableDelete => "tableDelete",
        Icon::RowAbove => "rowAbove",
        Icon::RowBelow => "rowBelow",
        Icon::ColLeft => "colLeft",
        Icon::ColRight => "colRight",
        Icon::CellMerge => "cellMerge",
        Icon::CellSplit => "cellSplit",
        Icon::TableSplit => "tableSplit",
        Icon::TableFit => "tableFit",
        Icon::RowsEven => "rowsEven",
        Icon::ColsEven => "colsEven",
        Icon::TextTurn => "textTurn",
        Icon::CellMargins => "cellMargins",
        Icon::TableText => "tableText",
        Icon::Shading => "shading",
        Icon::Borders => "borders",
        _ => return None,
    })
}

mod letters;
#[cfg(not(target_arch = "wasm32"))]
mod svg;
