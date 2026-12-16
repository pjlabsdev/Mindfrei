# Mindfrei-App-Icon

Eine zentrale Idee, die sich in fünf farbige Gedanken verzweigt: die Mindmap selbst als Zeichen.
Vollflächige 512er-Kachel mit `rx=112`, Türkis-Verlauf mit weichem Leuchten hinter dem Mittelpunkt,
spitz zulaufende Äste wie in der Arbeitsfläche („Spitz zulaufend“). Eigene Geometrie, nichts übernommen.

| Farbe | Hex | Verwendung |
|---|---|---|
| Türkis hell → tief | `#1fc2b6` → `#0a6660` | Fläche (hell) |
| Schwarz | `#2a2a2c` → `#050505` | Fläche (dunkel), wie die dunklen System-Icons |
| Papier | `#fdf8ee` | Äste, Ringe, Mittelpunkt |
| Tinte | `#0b2f2d` | Textzeilen im Mittelpunkt |
| Koralle, Gelb, Himmel, Grün, Lila | `#ff7a5c` `#ffc53d` `#6cc6ff` `#7ee08a` `#b48cff` | Gedanken |

`python3 packaging/icon_svg.py` schreibt `mindfrei.svg` (hell) und `mindfrei-dark.svg` (dunkel);
`python3 packaging/icons.py` erzeugt daraus 1024-PNG, das macOS-Icon (Körper 784/1024 mit Schatten, damit es im Dock nicht zu groß wirkt),
`.icns`, `.ico` und die hicolor-Größen für Linux.
