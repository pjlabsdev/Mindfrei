//! Pfeile, Anordnungsarten, Richtungen, Formen und Linienarten.

use super::*;

/// Beziehungspfeil zwischen zwei beliebigen Punkten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrow {
    pub from: NodeId,
    pub to: NodeId,
    pub label: String,
    pub color: Option<String>,
    /// von Hand gebogene Linie: Ziehpunkte relativ zur Mitte von Anfangs- bzw. Zielpunkt
    #[serde(default)]
    pub bend: Option<[(f32, f32); 2]>,
    /// Aussehen der Linie (siehe `look::ArrowLook::encode`); None = Standard
    #[serde(default)]
    pub look: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutKind {
    /// Klassische Mindmap: Äste links und rechts der Mitte
    Mindmap,
    /// Alle Äste nach rechts
    Logic,
    /// Alle Äste nach links
    Left,
    /// Organigramm: von oben nach unten
    OrgChart,
    /// Baumdiagramm: Hauptäste nebeneinander, darunter eingerückte Listen
    Tree,
    /// Zeitachse: Hauptäste auf einer Linie, Unterpunkte abwechselnd oben und unten
    Timeline,
    /// Fischgräte (Ishikawa): Kopf rechts, Gräten nach links
    Fishbone,
    /// Mindmap, Hauptäste der Reihe nach im Uhrzeigersinn verteilt
    Clockwise,
    /// Hauptäste über und unter der Mitte
    UpDown,
    /// Organigramm von unten nach oben
    OrgUp,
    /// Gliederung: alles als eingerückte Liste unter der Mitte
    Outline,
    /// Baum nach oben: Hauptäste über der Mitte, Listen darüber
    TreeUp,
    /// Klammerdiagramm nach rechts
    BracketRight,
    /// Klammerdiagramm nach links
    BracketLeft,
    /// Klammerdiagramm zu beiden Seiten
    Bracket,
    /// Fischgräte mit Kopf links
    FishboneLeft,
    /// Zeitachse von oben nach unten, Hauptäste abwechselnd links und rechts
    TimelineVertical,
    /// Zeitachse in Zeilen (Schlangenlinie)
    TimelineWave,
    /// Zeitachse mit allen Unterpunkten unter der Achse
    TimelineBelow,
    /// Runde Mindmap: Hauptäste auf einem Bogen um die Mitte
    Radial,
    /// Zeilen: Hauptäste untereinander, ihre Unterpunkte nebeneinander
    Rows,
    /// Raster: Hauptäste als Kacheln in Zeilen und Spalten
    Grid,
    /// Matrix: Hauptäste als Zeilen einer Tabelle, ihre Unterpunkte in den Spalten
    Matrix,
    /// Matrix: Hauptäste als Spalten, ihre Unterpunkte in den Zeilen
    MatrixColumns,
    /// Baumtabelle: Mitte als Titel, Hauptäste als Spaltenköpfe, darunter ihre Äste
    TreeTable,
    /// Vier Ecken: Hauptäste reihum nach rechts oben, rechts unten, links unten, links oben
    FourCorners,
    /// Sonnendiagramm: jede Ebene ein Ring, Äste als Abschnitte
    Sunburst,
    /// Blasen: Äste strahlenförmig um ihren Elternpunkt, als Kreise
    Bubble,
    /// Zeitachse nach links
    TimelineLeft,
    /// Fischgräte mit Kopf oben, Gräten nach unten
    FishboneTop,
    /// Fischgräte mit Kopf unten, Gräten nach oben
    FishboneBottom,
}

impl LayoutKind {
    /// Achsen dieser Anordnung sind Gitter oder Ringe (feine Linien ohne Pfeil), keine Zeitachse
    pub fn plain_axes(self) -> bool {
        matches!(self, LayoutKind::Matrix | LayoutKind::MatrixColumns | LayoutKind::TreeTable | LayoutKind::Sunburst)
    }

    /// Lässt sich das zentrale Thema für sich verschieben? Bei Achsen, Tabellen und Ringen gehört
    /// es fest zur Zeichnung; dort bewegt sich nur die ganze Map.
    pub fn center_moves_alone(self) -> bool {
        use LayoutKind::*;
        !(self.fishbone() || matches!(self, Timeline | TimelineBelow | TimelineLeft | TimelineWave | TimelineVertical | Matrix | MatrixColumns | TreeTable | Sunburst | Bubble))
    }

    pub const ALL: [LayoutKind; 31] = [
        LayoutKind::Mindmap,
        LayoutKind::Clockwise,
        LayoutKind::Radial,
        LayoutKind::UpDown,
        LayoutKind::Logic,
        LayoutKind::Left,
        LayoutKind::BracketRight,
        LayoutKind::BracketLeft,
        LayoutKind::Bracket,
        LayoutKind::OrgChart,
        LayoutKind::OrgUp,
        LayoutKind::Tree,
        LayoutKind::TreeUp,
        LayoutKind::Outline,
        LayoutKind::Rows,
        LayoutKind::Grid,
        LayoutKind::Timeline,
        LayoutKind::TimelineBelow,
        LayoutKind::TimelineVertical,
        LayoutKind::TimelineWave,
        LayoutKind::Fishbone,
        LayoutKind::FishboneLeft,
        LayoutKind::FishboneTop,
        LayoutKind::FishboneBottom,
        LayoutKind::TimelineLeft,
        LayoutKind::Matrix,
        LayoutKind::MatrixColumns,
        LayoutKind::TreeTable,
        LayoutKind::FourCorners,
        LayoutKind::Sunburst,
        LayoutKind::Bubble,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LayoutKind::Mindmap => "Mindmap",
            LayoutKind::Logic => "Rechts",
            LayoutKind::Left => "Links",
            LayoutKind::OrgChart => "Organigramm",
            LayoutKind::Tree => "Baum",
            LayoutKind::Timeline => "Zeitachse",
            LayoutKind::Fishbone => "Fischgräte",
            LayoutKind::Clockwise => "Uhrzeigersinn",
            LayoutKind::UpDown => "Oben und unten",
            LayoutKind::OrgUp => "Organigramm nach oben",
            LayoutKind::Outline => "Gliederung",
            LayoutKind::TreeUp => "Baum nach oben",
            LayoutKind::BracketRight => "Klammer rechts",
            LayoutKind::BracketLeft => "Klammer links",
            LayoutKind::Bracket => "Klammer beidseitig",
            LayoutKind::FishboneLeft => "Fischgräte links",
            LayoutKind::TimelineVertical => "Zeitachse senkrecht",
            LayoutKind::TimelineWave => "Zeitachse in Zeilen",
            LayoutKind::TimelineBelow => "Zeitachse einseitig",
            LayoutKind::Radial => "Rund",
            LayoutKind::Rows => "Zeilen",
            LayoutKind::Grid => "Raster",
            LayoutKind::Matrix => "Matrix (Zeilen)",
            LayoutKind::MatrixColumns => "Matrix (Spalten)",
            LayoutKind::TreeTable => "Baumtabelle",
            LayoutKind::FourCorners => "Vier Ecken",
            LayoutKind::Sunburst => "Sonnendiagramm",
            LayoutKind::Bubble => "Blasen",
            LayoutKind::TimelineLeft => "Zeitachse nach links",
            LayoutKind::FishboneTop => "Fischgräte oben",
            LayoutKind::FishboneBottom => "Fischgräte unten",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            LayoutKind::Mindmap => "mindmap",
            LayoutKind::Logic => "right",
            LayoutKind::Left => "left",
            LayoutKind::OrgChart => "org",
            LayoutKind::Tree => "tree",
            LayoutKind::Timeline => "timeline",
            LayoutKind::Fishbone => "fishbone",
            LayoutKind::Clockwise => "clockwise",
            LayoutKind::UpDown => "updown",
            LayoutKind::OrgUp => "orgUp",
            LayoutKind::Outline => "outline",
            LayoutKind::TreeUp => "treeUp",
            LayoutKind::BracketRight => "bracketRight",
            LayoutKind::BracketLeft => "bracketLeft",
            LayoutKind::Bracket => "bracket",
            LayoutKind::FishboneLeft => "fishboneLeft",
            LayoutKind::TimelineVertical => "timelineVertical",
            LayoutKind::TimelineWave => "timelineWave",
            LayoutKind::TimelineBelow => "timelineBelow",
            LayoutKind::Radial => "radial",
            LayoutKind::Rows => "rows",
            LayoutKind::Grid => "grid",
            LayoutKind::Matrix => "matrix",
            LayoutKind::MatrixColumns => "matrixColumns",
            LayoutKind::TreeTable => "treeTable",
            LayoutKind::FourCorners => "fourCorners",
            LayoutKind::Sunburst => "sunburst",
            LayoutKind::Bubble => "bubble",
            LayoutKind::TimelineLeft => "timelineLeft",
            LayoutKind::FishboneTop => "fishboneTop",
            LayoutKind::FishboneBottom => "fishboneBottom",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_lowercase();
        Self::ALL.into_iter().find(|k| k.id().to_lowercase() == s || k.label().to_lowercase() == s || (s == "logic" && *k == LayoutKind::Logic))
    }
    /// Klammern statt Linien zu den Unterpunkten
    pub fn brackets(self) -> bool {
        matches!(self, LayoutKind::BracketRight | LayoutKind::BracketLeft | LayoutKind::Bracket)
    }
    /// Fischgräte in einer der vier Richtungen
    pub fn fishbone(self) -> bool {
        matches!(self, LayoutKind::Fishbone | LayoutKind::FishboneLeft | LayoutKind::FishboneTop | LayoutKind::FishboneBottom)
    }
    /// Punkte auf Ringen um die Mitte
    pub fn rings(self) -> bool {
        matches!(self, LayoutKind::Sunburst | LayoutKind::Bubble)
    }
    /// Hauptäste links und rechts der Mitte frei wählbar (Seite des Punkts zählt)
    pub fn two_sided(self) -> bool {
        matches!(self, LayoutKind::Mindmap | LayoutKind::Bracket)
    }
}

/// Ausrichtung einer Anordnung: wohin die Äste von der Mitte aus wachsen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// links und rechts der Mitte
    Both,
    Right,
    Left,
    /// über und unter der Mitte
    Vertical,
    Down,
    Up,
}

impl Direction {
    pub const ALL: [Direction; 6] = [Direction::Both, Direction::Right, Direction::Left, Direction::Vertical, Direction::Down, Direction::Up];
    pub fn label(self) -> &'static str {
        match self {
            Direction::Both => "Beidseitig",
            Direction::Right => "Rechts",
            Direction::Left => "Links",
            Direction::Vertical => "Oben und unten",
            Direction::Down => "Unten",
            Direction::Up => "Oben",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Direction::Both => "both",
            Direction::Right => "right",
            Direction::Left => "left",
            Direction::Vertical => "vertical",
            Direction::Down => "down",
            Direction::Up => "up",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_lowercase();
        Self::ALL.into_iter().find(|d| d.id() == s || d.label().to_lowercase() == s)
    }
}

impl LayoutKind {
    /// Ausrichtung der Anordnung; `None`, wenn sie keine eindeutige hat (Raster, Zeilen …).
    pub fn direction(self) -> Option<Direction> {
        use LayoutKind as L;
        Some(match self {
            L::Mindmap | L::Clockwise | L::Radial | L::Bracket | L::FourCorners | L::Sunburst | L::Bubble => Direction::Both,
            L::TimelineLeft => Direction::Left,
            L::Logic | L::BracketRight | L::Timeline | L::TimelineBelow | L::TimelineWave | L::FishboneLeft => Direction::Right,
            L::Left | L::BracketLeft | L::Fishbone => Direction::Left,
            L::UpDown => Direction::Vertical,
            L::OrgChart | L::Tree | L::TimelineVertical | L::FishboneTop => Direction::Down,
            L::OrgUp | L::TreeUp | L::FishboneBottom => Direction::Up,
            L::Rows | L::Grid | L::Outline | L::Matrix | L::MatrixColumns | L::TreeTable => return None,
        })
    }
    /// Dieselbe Art von Anordnung in der gewünschten Ausrichtung. Hat die Art keine solche
    /// Spielart, wird die Mindmap-Anordnung dieser Ausrichtung gewählt.
    pub fn with_direction(self, dir: Direction) -> LayoutKind {
        use Direction as D;
        use LayoutKind as L;
        let same = match (self, dir) {
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Right) => Some(L::BracketRight),
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Left) => Some(L::BracketLeft),
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Both) => Some(L::Bracket),
            (L::Tree | L::TreeUp, D::Down) => Some(L::Tree),
            (L::Tree | L::TreeUp, D::Up) => Some(L::TreeUp),
            // Fischgräte: Kopf rechts heißt Gräten nach links
            (k, D::Left) if k.fishbone() => Some(L::Fishbone),
            (k, D::Right) if k.fishbone() => Some(L::FishboneLeft),
            (k, D::Down) if k.fishbone() => Some(L::FishboneTop),
            (k, D::Up) if k.fishbone() => Some(L::FishboneBottom),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Right) => Some(if matches!(self, L::TimelineVertical | L::TimelineLeft) { L::Timeline } else { self }),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Down) => Some(L::TimelineVertical),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Left) => Some(L::TimelineLeft),
            (L::Clockwise | L::Radial | L::FourCorners | L::Sunburst | L::Bubble, D::Both) => Some(self),
            _ => None,
        };
        same.unwrap_or(match dir {
            D::Both => L::Mindmap,
            D::Right => L::Logic,
            D::Left => L::Left,
            D::Vertical => L::UpDown,
            D::Down => L::OrgChart,
            D::Up => L::OrgUp,
        })
    }
}

/// Form der Unterpunkte (ab Ebene 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Underline,
    Rounded,
    Rect,
    Capsule,
    Plain,
}

impl Shape {
    pub const ALL: [Shape; 5] = [Shape::Underline, Shape::Rounded, Shape::Rect, Shape::Capsule, Shape::Plain];
    pub fn label(self) -> &'static str {
        match self {
            Shape::Underline => "Unterstrichen",
            Shape::Rounded => "Abgerundet",
            Shape::Rect => "Rechteck",
            Shape::Capsule => "Kapsel",
            Shape::Plain => "Nur Text",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Shape::Underline => "underline",
            Shape::Rounded => "rounded",
            Shape::Rect => "rect",
            Shape::Capsule => "capsule",
            Shape::Plain => "plain",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == s.trim())
    }
}

/// Linienführung der Kanten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineStyle {
    Curve,
    Straight,
    Elbow,
    Taper,
    /// Winkel mit abgerundeten Ecken
    RoundElbow,
    /// Bogen: verlässt den Elternpunkt quer und läuft in den Unterpunkt ein
    Arc,
}

impl LineStyle {
    pub const ALL: [LineStyle; 6] = [LineStyle::Curve, LineStyle::Taper, LineStyle::Elbow, LineStyle::RoundElbow, LineStyle::Arc, LineStyle::Straight];
    pub fn label(self) -> &'static str {
        match self {
            LineStyle::Curve => "Kurve",
            LineStyle::Straight => "Gerade",
            LineStyle::Elbow => "Winkel",
            LineStyle::Taper => "Spitz zulaufend",
            LineStyle::RoundElbow => "Winkel abgerundet",
            LineStyle::Arc => "Bogen",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            LineStyle::Curve => "curve",
            LineStyle::Straight => "straight",
            LineStyle::Elbow => "elbow",
            LineStyle::Taper => "taper",
            LineStyle::RoundElbow => "roundElbow",
            LineStyle::Arc => "arc",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == s.trim())
    }
}
