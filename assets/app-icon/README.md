# PJmind-App-Icon

Ein Blatt mit einer kleinen Mindmap auf PJmind-Türkis, nach den Icon-Regeln der Crafting Apps:
vollflächige 512er-Kachel mit `rx=112`, genau drei Farben, das Blatt um −6° gedreht, gleiche
Strichstärken wie beim GridCraft-Icon. Eigene Geometrie, nichts übernommen.

| Farbe | Hex | Verwendung |
|---|---|---|
| Tinte | `#0b0b0c` | Linien und Umrisse |
| Papier | `#efe9dc` | Blatt |
| PJmind-Türkis (hell) | `#13a39b` | Fläche, Themen |
| PJmind-Türkis (dunkel) | `#0b4a47` | Fläche der dunklen Variante |

`pjmind.svg` (hell) und `pjmind-dark.svg` (dunkel) sind die Vorlagen; `python3 packaging/icons.py`
erzeugt daraus 1024-PNG, das macOS-Icon auf Apples Raster (824/1024), `.icns`, `.ico` und die
hicolor-Größen für Linux.
