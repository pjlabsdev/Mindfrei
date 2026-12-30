# Herkunft der Inhalte

Jede Nicht-Code-Datei dieses Projekts mit Urheber, Quelle und Lizenz. Mindfrei enthält keine Grafiken,
Vorlagen, Schriften oder Beispieldateien anderer Mindmap-Programme; die Symbole der Oberfläche sind
eigene Zeichnungen, nicht aus Office übernommen; Designvorlagen, Farbthemen,
Symbole und Vorlagen sind im Code eigens gestaltet.

| Datei | Urheber | Quelle | Lizenz | Hinweis |
|---|---|---|---|---|
| `crates/core/src/bewegung.rs` | Mindfrei | eigene Kollisionsprüfung beim Verschieben | MIT OR Apache-2.0 | |
| `crates/ui-egui/src/app/drag_out/mac.rs` | storytold (craft-libs), Mindfrei | [craft-libs](https://github.com/storytold/craft-libs), `crates/appkit/src/drag_out.rs` | MIT OR Apache-2.0 | auf eine einzelne Datei vereinfacht |
| `assets/i18n/*.tsv` | Mindfrei | eigene Übersetzungen der Oberflächentexte | MIT OR Apache-2.0 | |
| `assets/help/*.md` | Mindfrei | eigene Bedienungshilfe (Hilfe › Bedienungshilfe, F1) in allen Sprachen der Oberfläche | MIT OR Apache-2.0 | |
| `assets/app-icon/mindfrei.svg`, `mindfrei-dark.svg` und alle daraus erzeugten PNG/ICO/ICNS samt einfarbigem `-symbolic.svg` | Mindfrei | eigene Gestaltung (`packaging/icon_svg.py`, `packaging/icons.py`) | MIT OR Apache-2.0 | eigene Geometrie, keine Grafik übernommen |
| `docs/screenshots/*.png` | Mindfrei | Bildschirmfotos der App mit einer eigenen Beispiel-Map | MIT OR Apache-2.0 | |
| `assets/ui-icons/*.svg` | Mindfrei | eigene Symbole der Oberfläche | MIT OR Apache-2.0 | eigene Geometrie: dünne Umrisse mit wenigen Farbakzenten, wie man es aus Office kennt; keine Grafik von dort übernommen. Zuordnung zu den Befehlen in `crates/ui-egui/src/app/icons.rs` (`svg_name`) |
| `assets/fonts/FiraSans-*.ttf` | Mozilla Foundation, Carrois Corporate | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Lato-*.ttf` | Łukasz Dziedzic | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/Poppins-*.ttf` | Indian Type Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Montserrat-*.ttf` | Julieta Ulanovsky u. a. | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Nunito-*.ttf` | Vernon Adams, Jacques Le Bailly | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Quicksand-*.ttf` | Andrew Paglinawan u. a. | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/WorkSans-*.ttf` | Wei Huang | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/DMSans-*.ttf` | Colophon Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IBMPlexSans-*.ttf` | IBM | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/AtkinsonHyperlegible-*.ttf` | Braille Institute | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Comfortaa-*.ttf` | Johan Aakerlund | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/Merriweather-*.ttf` | Sorkin Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/PlayfairDisplay-*.ttf` | Claus Eggers Sørensen | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/SourceSerif4-*.ttf` | Adobe (Frank Grießhammer) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IBMPlexSerif-*.ttf` | IBM | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/LibreBaskerville-*.ttf` | Impallari Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/JetBrainsMono-*.ttf` | JetBrains | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Caveat-*.ttf` | Impallari Type | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Kalam-*.ttf` | Indian Type Foundry | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PatrickHand-*.ttf` | Patrick Wagesreiter | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein (inkl. Umlaute, €, Pfeile) reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Carlito-*.ttf` | Carlito Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Caladea-*.ttf` | Caladea Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Arimo-*.ttf` | Arimo Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Tinos-*.ttf` | Tinos Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Cousine-*.ttf` | Cousine Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Gelasio-*.ttf` | Gelasio Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Inter-*.ttf` | Inter Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Roboto-*.ttf` | Roboto Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/OpenSans-*.ttf` | Open Sans Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/NotoSans-*.ttf` | Noto Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/SourceSans3-*.ttf` | Adobe | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/PTSans-*.ttf` | ParaType Ltd | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Raleway-*.ttf` | Raleway Project Authors (impallari@gmail.com) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/Rubik-*.ttf` | Rubik Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Karla-*.ttf` | Karla Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Mulish-*.ttf` | Mulish Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Manrope-*.ttf` | Manrope Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Outfit-*.ttf` | Outfit Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PlusJakartaSans-*.ttf` | Plus Jakarta Sans Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Figtree-*.ttf` | Figtree Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Lexend-*.ttf` | Lexend Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Urbanist-*.ttf` | Urbanist Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Jost-*.ttf` | Jost Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Barlow-*.ttf` | Barlow Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Cabin-*.ttf` | Cabin Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/TitilliumWeb-*.ttf` | Accademia di Belle Arti di Urbino and students of MA course of Visual design | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Exo2-*.ttf` | Exo 2 Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Hind-*.ttf` | Indian Type Foundry (info@indiantypefoundry.com) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Asap-*.ttf` | Asap Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Overpass-*.ttf` | Overpass Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PublicSans-*.ttf` | Public Sans Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/RedHatDisplay-*.ttf` | Red Hat Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/SpaceGrotesk-*.ttf` | Space Grotesk Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Signika-*.ttf` | Signika Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Dosis-*.ttf` | Dosis Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Sora-*.ttf` | Sora Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Archivo-*.ttf` | Archivo Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/ArchivoNarrow-*.ttf` | Archivo Narrow Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/RobotoCondensed-*.ttf` | Google Inc | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/BarlowCondensed-*.ttf` | Barlow Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/NotoSerif-*.ttf` | Noto Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/PTSerif-*.ttf` | ParaType Ltd | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Lora-*.ttf` | Lora Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/EBGaramond-*.ttf` | EB Garamond Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/CrimsonPro-*.ttf` | Crimson Pro Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/CormorantGaramond-*.ttf` | Cormorant Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Bitter-*.ttf` | Bitter Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Spectral-*.ttf` | Spectral Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Alegreya-*.ttf` | Alegreya Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Vollkorn-*.ttf` | Vollkorn Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Newsreader-*.ttf` | Newsreader Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Literata-*.ttf` | Literata Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Domine-*.ttf` | Domine Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Arvo-*.ttf` | Anton Koovit | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/ZillaSlab-*.ttf` | Mozilla Foundation | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/RobotoSlab-*.ttf` | Google | [Google Fonts](https://github.com/google/fonts) | Apache-2.0 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/SourceCodePro-*.ttf` | Adobe | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/FiraCode-*.ttf` | Fira Code Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IBMPlexMono-*.ttf` | IBM Corp | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/RobotoMono-*.ttf` | Roboto Mono Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/SpaceMono-*.ttf` | Space Mono Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Inconsolata-*.ttf` | Inconsolata Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/ComicNeue-*.ttf` | Comic Neue Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/DancingScript-*.ttf` | Dancing Script Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/ShantellSans-*.ttf` | Shantell Sans Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/IndieFlower-*.ttf` | Indie Flower Authors (kimberlygeswein.com) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/ArchitectsDaughter-*.ttf` | Kimberly Geswein (kimberlygeswein.com) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Pacifico-*.ttf` | Pacifico Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/GreatVibes-*.ttf` | Great Vibes Pro Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Sacramento-*.ttf` | Brian J. Bonislawsky DBA Astigmatic (AOETI) (astigma@astigmatic.com) | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/PermanentMarker-*.ttf` | Font Diner | [Google Fonts](https://github.com/google/fonts) | Apache-2.0 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Oswald-*.ttf` | Oswald Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/JosefinSans-*.ttf` | Josefin Sans Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/JosefinSlab-*.ttf` | Josefin Slab Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/Cinzel-*.ttf` | Cinzel Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Orbitron-*.ttf` | Orbitron Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/AmaticSC-*.ttf` | Amatic SC Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/BebasNeue-*.ttf` | Bebas Neue Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/Anton-*.ttf` | Anton Project Authors | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | auf Latein reduziert, variable Schriften auf Regular/Bold festgelegt |
| `assets/fonts/AbrilFatface-*.ttf` | TypeTogether | [Google Fonts](https://github.com/google/fonts) | SIL OFL 1.1 (`assets/fonts/licenses`) | unverändert (geschützter Name) |
| `assets/fonts/DejaVuSans.ttf` | Bitstream, DejaVu-Team | [DejaVu Fonts](https://dejavu-fonts.github.io/) | Bitstream Vera License, DejaVu-Änderungen gemeinfrei (`assets/fonts/licenses/DejaVu-LICENSE.txt`) | unverändert; nur Rückfall für Formel- und Sonderzeichen, Pfeile, Tastensymbole, Griechisch und Kyrillisch |

Übernommene Ideen und Code-Muster: Menüband, Titelleiste, KeyTips, Farbpalette, Befehls-Engine und
Update-Ablauf nach [GridCraft](https://github.com/storytold/gridcraft) und
[craft-libs](https://github.com/storytold/craft-libs) (MIT OR Apache-2.0).
`crates/native-crash` (Absturzbericht bei Fehlern in Treibern und Systembibliotheken) ist fast unverändert
`craft-native-crash` aus craft-libs. Das Einfügen kopierter Bilddateien folgt
[WordCraft](https://github.com/storytold/wordcraft), die sichtbare Zwischendatei beim Speichern
`craft-cloud-local` aus craft-libs (alle MIT OR Apache-2.0).

Die 74 Cliparts (`media::CLIPARTS`, gezeichnet in `crates/ui-egui/src/app/draw.rs`), die Vorlagen
(`crates/core/src/templates.rs`), Füllmuster und Symbole und der Formelsatz
(`crates/core/src/formula.rs`) sind eigene Arbeit im Code, ohne fremde Grafiken; Ideen wie
handgezeichnete Schraffur oder die Präsentation Ast für Ast sind nur als Anregung genommen.
Die Rechtschreibprüfung nutzt die Bibliothek spellbook (MPL-2.0) und Hunspell-Wörterbücher, die
schon auf dem Rechner liegen; Mindfrei liefert selbst kein Wörterbuch mit.
Wortschätze für Synonyme lädt Mindfrei erst auf Wunsch aus dem LibreOffice-Projekt
(https://github.com/LibreOffice/dictionaries): OpenThesaurus (Deutsch, LGPL), WordNet (Englisch,
Lizenz der Princeton University), OpenThesaurus-es (Spanisch, LGPL 2.1), Thésaurus (Französisch,
LGPL 2.1) und Onto.PT (Portugiesisch, CC BY 3.0). Mitgeliefert wird keiner davon.
Der Import des binären .emmx-Formats (`crates/core/src/kiwi.rs`, `import.rs`) liest das offene
Kiwi-Schemaformat von Evan Wallace (MIT); der dort hinterlegte Schlüssel zum Lesen des
Dateischemas dient nur dem Öffnen vorhandener Dateien (Interoperabilität), es werden keine
Inhalte oder Beispieldateien des Herstellers mitgeliefert.
