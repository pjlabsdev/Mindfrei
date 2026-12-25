# Mindfrei-App-Icon

Eine zentrale Idee, die sich in fünf farbige Gedanken verzweigt: die Mindmap selbst als Zeichen.
Eigene Geometrie, nichts übernommen.

| Farbe | Hex | Verwendung |
|---|---|---|
| Türkis hell → tief | `#1fb0a4` → `#0a5b59` | Kachel (hell) |
| Graphit | `#35393b` → `#0e1011` | Kachel (dunkel), mit heller Kante, damit sie sich von einer dunklen Taskleiste abhebt |
| Weiß | `#ffffff` | Äste, Ringe, Mittelpunkt |
| Tinte | `#0f6f6a` | Textzeilen im Mittelpunkt |
| Koralle, Gelb, Himmel, Grün, Lila | `#ee6243` `#f2ad2a` `#3f9fe0` `#4dbb66` `#8f6ae0` | Gedanken |

## Je System

| System | Kachel | Dateien |
|---|---|---|
| Windows | füllt die ganze Fläche | `mindfrei.ico` (15 Größen von 16 bis 256) |
| macOS | Apples Raster, Körper 824/1024 mit Schatten, damit sie im Dock so groß ist wie andere Programme | `mindfrei.icns` |
| Linux | etwas Rand, einfarbiges Symbol für GNOME | `hicolor/` |

## Je Größe

Ein verkleinertes großes Icon wird unscharf. Deshalb drei Zeichnungen: ab 72 Pixeln mit Ringen und
Textzeilen, von 28 bis 71 ohne Ringe, bis 27 nur Mittelpunkt, Äste und Gedanken. Die beiden kleineren
liegen auf ganzen Pixeln.

`python3 packaging/icon_svg.py` schreibt `mindfrei.svg` und `mindfrei-dark.svg`,
`python3 packaging/icons.py` erzeugt alle übrigen Dateien.
