# Regeln für Agenten in diesem Repository

- Jede Funktion ist ein registrierter Befehl in `crates/core/src/engine.rs`; Menüband, Tasten,
  KeyTips, Befehlssuche, CLI und MCP rufen dieselben Befehle. Neue Funktionen zuerst als Befehl,
  dann in der Oberfläche.
- Der Kern (`crates/core`) hat keine Oberfläche und kein egui; Farben über `ecolor`.
- Vor jedem Commit: `cargo test` und `cargo clippy --all-targets -- -D warnings`.
- Keine Grafiken, Vorlagen oder Schriften anderer Hersteller; neue Dateien in `ATTRIBUTION.md`.
  Ausnahme: Symbole der Oberfläche kommen aus den Fluent UI System Icons (MIT, `assets/fluent-icons`),
  wie in Word; ein neues Symbol dort ablegen (16/20/24, `_regular` und `_filled`), Farbe in `icons::office_tint` und in `fluent_svgs.rs` und
  `icons::fluent_name` eintragen.
- Funktionsnamen in eigenen Worten, keine Produkt- oder Markennamen anderer Hersteller.
- Kein Code ohne Grund mit `panic`, `unwrap` auf Benutzerdaten oder Index ohne Prüfung;
  Punkt-Kennungen aus Parametern immer über `Session::node_ref` bzw. `target`.
- Texte der Oberfläche auf Deutsch schreiben und mit `i18n::tr`/`trf` ausgeben; der deutsche Text ist der Schlüssel. Jeder neue Text braucht eine Zeile in jeder Datei unter `assets/i18n/` (Test `catalogs_complete` und `everything_visible_is_translated` prüfen das). Neue Sprache: siehe `assets/i18n/README.md`.
