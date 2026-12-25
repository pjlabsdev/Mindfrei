# Mindfrei-App-Icon

Eine zentrale Idee, die sich in fünf farbige Gedanken verzweigt: die Mindmap selbst als Zeichen.
Eigene Geometrie, nichts übernommen.

| Farbe | Hex | Verwendung |
|---|---|---|
| Türkis hell → tief | `#27c4b7` → `#085e5b` | Kachel (hell) |
| Graphit | `#35393b` → `#0e1011` | Kachel (dunkel), mit heller Kante, damit sie sich von einer dunklen Taskleiste abhebt |
| Papier | `#fdf8ee` | Äste, Ringe, Mittelpunkt |
| Tinte | `#0b3a38` | Textzeilen im Mittelpunkt |
| Koralle, Gelb, Himmel, Grün, Lila | `#f9633f` `#f9b21f` `#4db2f7` `#5fd070` `#a178f8` | Gedanken |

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
