# Herkunft der Inhalte

Jede Nicht-Code-Datei dieses Projekts mit Urheber, Quelle und Lizenz. Mindfrei enthält keine Grafiken,
Vorlagen, Schriften oder Beispieldateien anderer Mindmap-Programme; die Symbole der Oberfläche stammen
aus WordCraft (MIT OR Apache-2.0), nicht aus Office selbst; Designvorlagen, Farbthemen,
Symbole und Vorlagen sind im Code eigens gestaltet.

| Datei | Urheber | Quelle | Lizenz | Hinweis |
|---|---|---|---|---|
| `crates/core/src/bewegung.rs` | Mindfrei | eigene Kollisionsprüfung beim Verschieben | MIT OR Apache-2.0 | |
| `assets/i18n/*.tsv` | Mindfrei | eigene Übersetzungen der Oberflächentexte | MIT OR Apache-2.0 | |
| `assets/help/*.md` | Mindfrei | eigene Bedienungshilfe (Hilfe › Bedienungshilfe, F1) in allen Sprachen der Oberfläche | MIT OR Apache-2.0 | |
| `assets/app-icon/mindfrei.svg`, `mindfrei-dark.svg` und alle daraus erzeugten PNG/ICO/ICNS | Mindfrei | eigene Gestaltung (`packaging/icon_svg.py`, `packaging/icons.py`) | MIT OR Apache-2.0 | eigene Geometrie, keine Grafik übernommen |
| `docs/screenshots/*.png` | Mindfrei | Bildschirmfotos der App mit einer eigenen Beispiel-Map | MIT OR Apache-2.0 | |
| `assets/ui-icons/gantt.svg` | Mindfrei | eigenes Symbol für die Gantt-Ansicht (Achsen und versetzte Balken) | MIT OR Apache-2.0 | eigene Geometrie, im Stil der übrigen Symbole |
| übrige `assets/ui-icons/*.svg` | WordCraft contributors | [storytold/wordcraft](https://github.com/storytold/wordcraft) `crates/ui-egui/icons/` (Stand main 2026-12-16) | MIT OR Apache-2.0 (`assets/ui-icons/LICENSE-MIT`, `LICENSE-APACHE`) | unverändert (`link.svg` ist eine eigene Zeichnung); Symbole der Oberfläche im Stil von Word, Zuordnung zu den Befehlen in `crates/ui-egui/src/app/icons.rs` (`svg_name`) |
| `assets/fonts/FiraSans-*.ttf` | Mozilla Foundation, Carrois Corporate | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Lato-*.ttf` | Łukasz Dziedzic | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Poppins-*.ttf` | Indian Type Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Montserrat-*.ttf` | Julieta Ulanovsky u. a. | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Nunito-*.ttf` | Vernon Adams, Jacques Le Bailly | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Quicksand-*.ttf` | Andrew Paglinawan u. a. | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/WorkSans-*.ttf` | Wei Huang | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/DMSans-*.ttf` | Colophon Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IBMPlexSans-*.ttf` | IBM | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/AtkinsonHyperlegible-*.ttf` | Braille Institute | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Comfortaa-*.ttf` | Johan Aakerlund | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Merriweather-*.ttf` | Sorkin Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PlayfairDisplay-*.ttf` | Claus Eggers Sørensen | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/SourceSerif4-*.ttf` | Adobe (Frank Grießhammer) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IBMPlexSerif-*.ttf` | IBM | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/LibreBaskerville-*.ttf` | Impallari Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/JetBrainsMono-*.ttf` | JetBrains | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Caveat-*.ttf` | Impallari Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Kalam-*.ttf` | Indian Type Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PatrickHand-*.ttf` | Patrick Wagesreiter | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/DejaVuSans.ttf` | Bitstream, DejaVu-Team | [DejaVu Fonts](https://dejavu-fonts.github.io/) | Bitstream Vera License, DejaVu-Änderungen gemeinfrei (`assets/fonts/licenses/DejaVu-LICENSE.txt`) | unverändert; nur Rückfall für Formel- und Sonderzeichen, Pfeile, Tastensymbole, Griechisch und Kyrillisch |

Übernommene Ideen und Code-Muster: Menüband, Titelleiste, KeyTips, Farbpalette, Befehls-Engine und
Update-Ablauf nach [GridCraft](https://github.com/storytold/gridcraft) und
[craft-libs](https://github.com/storytold/craft-libs) (MIT OR Apache-2.0).

Die 74 Cliparts (`media::CLIPARTS`, gezeichnet in `crates/ui-egui/src/app/draw.rs`), die Vorlagen
(`crates/core/src/templates.rs`), Füllmuster und Symbole und der Formelsatz
(`crates/core/src/formula.rs`) sind eigene Arbeit im Code, ohne fremde Grafiken; Ideen wie
handgezeichnete Schraffur oder die Präsentation Ast für Ast sind nur als Anregung genommen.
Die Rechtschreibprüfung nutzt die Bibliothek spellbook (MPL-2.0) und Hunspell-Wörterbücher, die
schon auf dem Rechner liegen; Mindfrei liefert selbst kein Wörterbuch mit.
Der Import des binären .emmx-Formats (`crates/core/src/kiwi.rs`, `import.rs`) liest das offene
Kiwi-Schemaformat von Evan Wallace (MIT); der dort hinterlegte Schlüssel zum Lesen des
Dateischemas dient nur dem Öffnen vorhandener Dateien (Interoperabilität), es werden keine
Inhalte oder Beispieldateien des Herstellers mitgeliefert.
