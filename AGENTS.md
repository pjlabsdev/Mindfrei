# Regeln für Agenten in diesem Repository

- Jede Funktion ist ein registrierter Befehl in `crates/core/src/engine.rs`; Menüband, Tasten,
  KeyTips, Befehlssuche, CLI und MCP rufen dieselben Befehle. Neue Funktionen zuerst als Befehl,
  dann in der Oberfläche.
- Der Kern (`crates/core`) hat keine Oberfläche und kein egui; Farben über `ecolor`.
- Vor jedem Commit: `cargo test` und `cargo clippy --all-targets -- -D warnings`.
- Keine Grafiken, Vorlagen oder Schriften anderer Hersteller; neue Dateien in `ATTRIBUTION.md`.
- Funktionsnamen in eigenen Worten, keine Produkt- oder Markennamen anderer Hersteller.
- Kein Code ohne Grund mit `panic`, `unwrap` auf Benutzerdaten oder Index ohne Prüfung;
  Punkt-Kennungen aus Parametern immer über `Session::node_ref` bzw. `target`.
- Texte der Oberfläche auf Deutsch.
