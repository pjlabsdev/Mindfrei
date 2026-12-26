//! Menüleiste oben am Bildschirm auf macOS (Mindfrei, Ablage, Bearbeiten, Einfügen,
//! Darstellung, Format, Extras, Tabelle, Fenster, Hilfe), wie sie jedes Mac-Programm hat. Das Menüband bleibt.
//!
//! Einträge mit Tastenkürzel wirken wie der Tastendruck selbst ([`Item::Key`]): die Leiste
//! zeigt das Kürzel, und Mindfrei bekommt dieselbe Taste wie bisher (auch in Textfeldern,
//! etwa Kopieren und Rückgängig beim Schreiben). Einträge ohne Kürzel rufen den Befehl auf
//! ([`Item::Run`]), aber nicht, solange ein Dialog offen ist.

// Nur macOS hat die Leiste; die Tabelle wird überall geprüft (Tests).
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use egui::{Key, Modifiers};

#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// Text, Kürzel wie „Cmd+Shift+S“; wirkt als Tastendruck
    Key(&'static str, &'static str),
    /// Text, Befehl, optionales Kürzel (nur angezeigt und vom System ausgelöst)
    Run(&'static str, &'static str, Option<&'static str>),
    /// Eintrag des Systems: services, hide, hideOthers, showAll, minimize, zoom, fullscreen, bringAllToFront
    System(&'static str),
    /// Untermenü mit den zuletzt geöffneten Mindmaps (nur bei eingeschalteter Liste wählbar)
    Recent,
    Sep,
}

use Item::*;

/// Menüs: Titel (übersetzt angezeigt) und Einträge. Das erste ist das Programm-Menü.
pub const MENUS: &[(&str, &[Item])] = &[
    (
        "Mindfrei",
        &[
            Run("Über Mindfrei", "help.about", None),
            Sep,
            Run("Einstellungen …", "file.options", Some("Cmd+Comma")),
            Sep,
            System("services"),
            Sep,
            System("hide"),
            System("hideOthers"),
            System("showAll"),
            Sep,
            Run("Mindfrei beenden", "app.quit", Some("Cmd+KeyQ")),
        ],
    ),
    (
        "Ablage",
        &[
            Key("Neu", "Cmd+KeyN"),
            Key("Öffnen …", "Cmd+KeyO"),
            Recent,
            Run("Versionen …", "file.versions", None),
            Sep,
            Run("Fenster schließen", "app.close", Some("Cmd+KeyW")),
            Key("Speichern", "Cmd+KeyS"),
            Key("Speichern unter …", "Cmd+Shift+KeyS"),
            Sep,
            Run("Importieren …", "file.import", None),
            Run("Exportieren …", "file.exportPage", None),
            Sep,
            Key("Drucken …", "Cmd+KeyP"),
        ],
    ),
    (
        "Bearbeiten",
        &[
            Key("Rückgängig", "Cmd+KeyZ"),
            Key("Wiederholen", "Cmd+Shift+KeyZ"),
            Run("Letzten Schritt wiederholen", "edit.repeat", None),
            Sep,
            Key("Ausschneiden", "Cmd+KeyX"),
            Key("Kopieren", "Cmd+KeyC"),
            Key("Einsetzen", "Cmd+KeyV"),
            Key("Nur Text einfügen", "Cmd+Alt+Shift+KeyV"),
            Run("Inhalte einfügen …", "edit.pasteSpecial", None),
            Key("Format kopieren", "Cmd+Shift+KeyC"),
            Key("Format einfügen", "Cmd+Shift+KeyV"),
            Sep,
            Key("Duplizieren", "Cmd+Shift+KeyD"),
            Key("Alles auswählen", "Cmd+KeyA"),
            Sep,
            Key("Suchen", "Cmd+KeyF"),
            Run("Nächster Treffer", "find.next", None),
            Run("Voriger Treffer", "find.prev", None),
            Run("Ersetzen …", "find.replace", None),
        ],
    ),
    (
        "Einfügen",
        &[
            Run("Unterpunkt", "node.child", None),
            Run("Nachbarpunkt", "node.sibling", None),
            Run("Hauptast", "node.main", None),
            Run("Zum Hauptast machen", "node.makeMain", None),
            Run("Freies Thema", "node.floating", None),
            Sep,
            Key("Link …", "Cmd+KeyK"),
            Run("Notiz", "node.note", None),
            Run("Bild …", "node.imagePick", None),
            Run("Bildschirmfoto …", "node.screenshot", None),
            Run("Anhang …", "node.attachment", None),
            Run("Erinnerung …", "node.remindEdit", None),
            Sep,
            Run("Schriftkopf", "view.titleBlock", None),
        ],
    ),
    (
        "Darstellung",
        &[
            Run("Mindmap", "view.map", None),
            Run("Gliederung", "view.outline", None),
            Run("Gantt", "view.gantt", None),
            Run("Brainstorming", "view.brainstorm", None),
            Run("Kanban", "view.kanban", None),
            Run("Folien", "view.slides", None),
            Sep,
            Key("Menüband ein/aus", "Cmd+Alt+KeyR"),
            Run("Eigenschaften ein/aus", "view.panel", None),
            Run("Dunkler Modus", "view.darkMode", None),
            Sep,
            Key("Vergrößern", "Cmd+Equal"),
            Key("Verkleinern", "Cmd+Minus"),
            Key("Zoom 100 %", "Cmd+Digit0"),
            Key("Einpassen", "Cmd+Alt+Digit0"),
            Sep,
            Key("Präsentation", "F5"),
            System("fullscreen"),
        ],
    ),
    (
        "Format",
        &[
            Key("Schriftart …", "Cmd+KeyD"),
            Run("Absatz …", "dialog.paragraph", None),
            Run("Thema formatieren …", "dialog.topic", None),
            Run("Form und Linie der Map …", "dialog.mapLook", None),
            Run("Fülleffekte …", "dialog.fillEffects", None),
            Run("Wasserzeichen …", "dialog.watermark", None),
            Sep,
            Key("Fett", "Cmd+KeyB"),
            Key("Kursiv", "Cmd+KeyI"),
            Key("Unterstrichen", "Cmd+KeyU"),
            Run("Hochgestellt", "format.script.super", None),
            Run("Tiefgestellt", "format.script.sub", None),
            Sep,
            Key("Schrift größer", "Cmd+BracketRight"),
            Key("Schrift kleiner", "Cmd+BracketLeft"),
            Run("Alle Formatierungen löschen", "format.clearChar", None),
            Sep,
            Run("Papierformat …", "view.pageTools", None),
            Run("Raster einstellen …", "view.gridSettings", None),
        ],
    ),
    (
        "Extras",
        &[
            Run("Rechtschreibung …", "spell.dialog", None),
            Run("Beim Schreiben prüfen", "spell.toggle", None),
            Run("Wörter zählen …", "words.count", None),
            Run("Synonyme …", "review.synonyms", None),
            Run("Barrierefreiheit prüfen", "review.access", None),
            Run("Mindmaps vergleichen …", "review.compare", None),
            Run("Änderungen anderer", "review.others", None),
            Run("Laut vorlesen", "speech.toggle", None),
            Sep,
            Run("Filter …", "view.filter", None),
            Run("Regeln fürs Aussehen …", "view.rules", None),
            Run("Zahlen hochrechnen …", "dialog.sums", None),
            Run("Reihe fortsetzen …", "edit.series", None),
            Run("Doppelte Punkte finden …", "review.duplicates", None),
            Run("Verweise hierher", "review.backlinks", None),
            Run("Quellen …", "view.sources", None),
            Sep,
            Run("Kommentar", "node.commentEdit", None),
            Run("Kommentare anzeigen", "view.comments", None),
            Sep,
            Run("Änderungen nachverfolgen", "track.set", None),
            Run("Überarbeitungsbereich", "view.changes", None),
            Run("Alle Änderungen annehmen", "track.acceptAll", None),
            Run("Alle Änderungen ablehnen", "track.rejectAll", None),
            Sep,
            Run("Sperren / Entsperren", "node.lock", None),
            Run("Mit Kennwort schützen …", "file.protect", None),
            Run("Persönliche Angaben entfernen …", "file.inspect", None),
            Sep,
            Run("Makros anzeigen …", "macro.manage", None),
            Run("Befehl suchen …", "help.palette", None),
            Run("Symbolleiste für den Schnellzugriff anpassen", "quick.customize", None),
        ],
    ),
    (
        "Tabelle",
        &[
            Run("Tabelle einfügen …", "table.insertDialog", None),
            Run("Tabelle zeichnen", "table.draw", None),
            Sep,
            Run("Zeilen oberhalb einfügen", "table.rowAbove", None),
            Run("Zeilen unterhalb einfügen", "table.rowBelow", None),
            Run("Spalten nach links einfügen", "table.colLeft", None),
            Run("Spalten nach rechts einfügen", "table.colRight", None),
            Sep,
            Run("Zeilen löschen", "table.deleteRows", None),
            Run("Spalten löschen", "table.deleteCols", None),
            Run("Tabelle löschen", "table.deleteTable", None),
            Sep,
            Run("Zellen verbinden", "table.mergeCells", None),
            Run("Zellen teilen …", "table.splitDialog", None),
            Sep,
            Run("Text in Tabelle umwandeln …", "table.fromTextDialog", None),
            Run("Tabelle in Text umwandeln …", "table.toTextDialog", None),
            Run("Sortieren …", "table.sortDialog", None),
            Run("Formel …", "table.formulaDialog", None),
            Run("Tabelleneigenschaften …", "table.props", None),
        ],
    ),
    (
        "Fenster",
        &[
            System("minimize"),
            System("zoom"),
            Sep,
            Run("Neues Fenster", "window.new", None),
            Run("Neues Fenster für diese Mindmap", "window.twin", None),
            Run("Nebeneinander anzeigen", "window.sideBySide", None),
            Run("Gemeinsam scrollen", "window.syncScroll", None),
            Run("Nächstes Fenster", "window.next", None),
            Run("Voriges Fenster", "window.prev", None),
            Sep,
            System("bringAllToFront"),
        ],
    ),
    (
        "Hilfe",
        &[
            Key("Bedienungshilfe", "F1"),
            Run("Tastenkürzel", "help.keys", None),
            Run("Nach Updates suchen …", "help.update", None),
        ],
    ),
];

/// Menü beim Rechtsklick auf das Symbol im Dock, wie bei Word: Die offenen Fenster darüber und Optionen,
/// Ausblenden und Beenden darunter trägt macOS selbst ein.
pub const DOCK: &[Item] = &[Recent, Sep, Run("Neue Mindmap", "window.new", None), Run("Öffnen …", "file.open", None)];

/// Tastendruck zu einem Kürzel (wie es die Menüleiste meldet).
pub fn key_of(accel: &str) -> Option<(Key, Modifiers)> {
    let mut m = Modifiers::NONE;
    let mut key = None;
    for part in accel.split('+') {
        match part {
            "Cmd" => m |= Modifiers::COMMAND,
            "Shift" => m |= Modifiers::SHIFT,
            "Alt" => m |= Modifiers::ALT,
            "Ctrl" => m |= Modifiers::CTRL,
            "Comma" => key = Some(Key::Comma),
            "Equal" => key = Some(Key::Equals),
            "Minus" => key = Some(Key::Minus),
            "BracketLeft" => key = Some(Key::OpenBracket),
            "BracketRight" => key = Some(Key::CloseBracket),
            p => {
                let name = p.strip_prefix("Key").or_else(|| p.strip_prefix("Digit")).unwrap_or(p);
                key = Key::from_name(name);
            }
        }
    }
    key.map(|k| (k, m))
}

/// Ereignisse für einen Tastendruck; Kopieren, Ausschneiden und Einsetzen wie egui sie meldet.
pub fn events_for(accel: &str, clipboard: impl FnOnce() -> Option<String>) -> Vec<egui::Event> {
    let Some((key, modifiers)) = key_of(accel) else { return Vec::new() };
    if modifiers == Modifiers::COMMAND {
        match key {
            Key::C => return vec![egui::Event::Copy],
            Key::X => return vec![egui::Event::Cut],
            Key::V => return clipboard().map(|t| vec![egui::Event::Paste(t)]).unwrap_or_default(),
            _ => {}
        }
    }
    let ev = |pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
    vec![ev(true), ev(false)]
}

/// Ordnet Kürzel aus der Menüleiste zwischen die übrigen Tasten ein. Die Leiste fängt ⌘V ab, bevor das
/// Fenster die Taste sieht. Braucht ein Bild länger, stünde es sonst hinter dem Esc, das danach kam. Vom
/// Kürzel bleiben im Fenster nur die Zusatztasten übrig: Dort gehört es hin, vom letzten aus gezählt.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn place(events: &mut Vec<egui::Event>, held: Modifiers, picked: Vec<(Modifiers, Vec<egui::Event>)>) {
    let same = |a: Modifiers, b: Modifiers| (a.command, a.shift, a.alt) == (b.command, b.shift, b.alt);
    // Abschnitte mit gleichen Zusatztasten: Ende und Tasten; `None`, wenn das Fenster selbst eine bekam
    let mut spans = vec![(0, Some(held))];
    for (i, e) in events.iter().enumerate() {
        match e {
            egui::Event::ModifiersChanged(m) => spans.push((i + 1, Some(*m))),
            egui::Event::Key { pressed: true, .. } => spans.last_mut().expect("nie leer").1 = None,
            _ => {}
        }
        spans.last_mut().expect("nie leer").0 = i + 1;
    }
    // Das Loslassen selbst gehört schon zum nächsten Abschnitt
    let (mut free, mut at) = (spans.len(), events.len());
    for (mods, evs) in picked.into_iter().rev() {
        if let Some(i) = spans[..free].iter().rposition(|s| s.1.is_some_and(|m| same(m, mods))) {
            (free, at) = (i, spans[i].0);
        }
        events.splice(at..at, evs);
    }
}

/// Eintrag zu einer Kennung „Menü/Nummer“, wie sie die Leiste meldet.
pub fn item(id: &str) -> Option<Item> {
    let (m, i) = id.split_once('/')?;
    let items = if m == "dock" { DOCK } else { MENUS.get(m.parse::<usize>().ok()?)?.1 };
    items.get(i.parse::<usize>().ok()?).copied()
}

/// Fragt erst nach einer Datei: Wer abbricht, braucht kein Fenster.
fn asks_first(it: &Item) -> bool {
    matches!(it, Item::Key("Öffnen …", _) | Item::Run(_, "file.import" | "file.open" | "app.quit", _))
}

/// Geht der Eintrag auch, wenn auf dem Mac keine Mindmap offen ist?
pub fn without_map(menu: &str, it: &Item) -> bool {
    match it {
        Item::Key(label, _) => ["Neu", "Öffnen …", "Bedienungshilfe"].contains(label),
        Item::Run(_, cmd, _) => menu == "Mindfrei" || menu == "Hilfe" || ["file.import", "window.new"].contains(cmd),
        Item::System(_) | Item::Recent | Item::Sep => true,
    }
}

/// Auswahl im Untermenü „Zuletzt geöffnete Mindmaps“.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentPick {
    Open(usize),
    /// die ganze Liste auf der Seite Öffnen
    More,
    Clear,
}

/// Kennung „recent/Nummer“, „recent/more“ oder „recent/clear“ aus der Leiste.
pub fn recent_pick(id: &str) -> Option<RecentPick> {
    match id.strip_prefix("recent/")? {
        "more" => Some(RecentPick::More),
        "clear" => Some(RecentPick::Clear),
        n => n.parse().ok().map(RecentPick::Open),
    }
}

#[cfg(target_os = "macos")]
mod dock;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod taskbar;
#[cfg(target_os = "macos")]
pub use mac::{install, poll, waiting};
/// Nur macOS hat die Leiste.
#[cfg(not(target_os = "macos"))]
pub fn waiting() -> bool {
    false
}

impl super::Mindfrei {
    /// Vor dem Bild: gewählte Menüeinträge abholen (nur macOS).
    pub(super) fn menubar_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        #[cfg(not(target_arch = "wasm32"))]
        super::drag_out::let_go(ctx, raw);
        #[cfg(target_os = "macos")]
        {
            install(ctx);
            // zuerst abholen: die Nummern gelten für die Liste, die noch im Menü steht
            let picked = poll();
            let resting = super::windows::resting();
            mac::sync_resting(resting);
            let mut keys = vec![];
            for id in picked {
                if id.starts_with("dock/") && !resting && (id.ends_with("/more") || !self.beh.own_window || self.modal_open()) {
                    // es geht in diesem Fenster weiter, und das kann im Dock liegen
                    for cmd in [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus] {
                        ctx.send_viewport_cmd_to(raw.viewport_id, cmd);
                    }
                }
                let id = match id.strip_prefix("dock/recent/") {
                    Some(rest) => format!("recent/{rest}"),
                    None => id,
                };
                self.wants_window |= resting && id != "recent/clear" && !item(&id).is_some_and(|i| asks_first(&i));
                if let Some(p) = recent_pick(&id) {
                    self.menu_recent(p);
                    continue;
                }
                match item(&id) {
                    Some(Item::Key(_, accel)) => {
                        let ev = events_for(accel, mac::pasteboard_text);
                        // kein Text in der Zwischenablage: vielleicht ein Bild
                        if ev.is_empty() && accel == "Cmd+KeyV" && self.edit.is_none() && ctx.memory(|m| m.focused().is_none()) {
                            self.request_paste(None);
                        }
                        keys.push((key_of(accel).map(|k| k.1).unwrap_or_default(), ev));
                    }
                    Some(Item::Run(_, cmd, _)) => self.menu_cmds.push(cmd),
                    _ => {}
                }
            }
            place(&mut raw.events, super::in_turn::held(ctx), keys);
            mac::sync_recent(self.recent_files());
        }
        #[cfg(windows)]
        if super::windows::running() {
            taskbar::removed().iter().for_each(|p| self.forget_recent(p));
            taskbar::sync(self.recent_files());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (ctx, raw);
    }

    /// Auswahl aus dem Untermenü der zuletzt geöffneten Mindmaps.
    fn menu_recent(&mut self, p: RecentPick) {
        match p {
            _ if self.modal_open() => {}
            RecentPick::Open(i) => self.open_recent(i),
            RecentPick::More => self.run("file.recent"),
            RecentPick::Clear => self.clear_recent(),
        }
    }

    /// Im Bild: Befehle aus der Menüleiste ausführen.
    pub(super) fn menubar_run(&mut self, ctx: &egui::Context) {
        // vorher Getipptes zuerst: Sonst beendet ⌘Q die App, ohne nach dem letzten Wort zu fragen
        if self.menu_cmds.is_empty() {
            return;
        }
        if super::in_turn::typing(ctx) {
            ctx.request_repaint();
            return;
        }
        for cmd in std::mem::take(&mut self.menu_cmds) {
            match cmd {
                #[cfg(not(target_arch = "wasm32"))]
                "app.quit" => self.quit(ctx),
                #[cfg(target_arch = "wasm32")]
                "app.quit" => {}
                "app.close" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                _ if self.modal_open() => {}
                _ => self.run(cmd),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_map_only_what_needs_none_can_be_chosen() {
        let on: Vec<&str> = MENUS
            .iter()
            .flat_map(|(menu, items)| items.iter().filter(|i| without_map(menu, i)))
            .filter_map(|i| match i {
                Item::Key(label, _) | Item::Run(label, ..) => Some(*label),
                _ => None,
            })
            .collect();
        assert_eq!(
            on,
            ["Über Mindfrei", "Einstellungen …", "Mindfrei beenden", "Neu", "Öffnen …", "Importieren …", "Neues Fenster", "Bedienungshilfe", "Tastenkürzel", "Nach Updates suchen …"]
        );
        let asks = MENUS.iter().flat_map(|m| m.1).filter(|i| asks_first(i)).count();
        assert_eq!(asks, 3);
    }

    /// F2, ⌘A, ⌘V, Esc in einem einzigen Bild: Eingefügt wird vor dem Esc.
    #[test]
    fn menu_keys_keep_their_place_between_the_others() {
        let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
        let (down, up) = (egui::Event::ModifiersChanged(cmd), egui::Event::ModifiersChanged(Modifiers::NONE));
        let key = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let menu = |n: &str| (Modifiers::COMMAND, vec![egui::Event::Text(n.into())]);
        let run = |mut ev: Vec<egui::Event>, held, picked| {
            place(&mut ev, held, picked);
            let name = |e: egui::Event| match e {
                egui::Event::Text(t) => Some(t),
                egui::Event::Key { key, .. } => Some(key.name().into()),
                _ => None,
            };
            ev.into_iter().filter_map(name).collect::<Vec<_>>().join(" ")
        };
        let two = vec![key(Key::F2), down.clone(), up.clone(), down.clone(), up.clone(), key(Key::Escape)];
        assert_eq!(run(two, Modifiers::NONE, vec![menu("a"), menu("v")]), "F2 a v Escape");
        // ⌘Ende kam im Fenster an und zählt nicht mit
        let own = vec![down.clone(), key(Key::End), up.clone(), key(Key::F2), down.clone(), up.clone(), key(Key::Escape)];
        assert_eq!(run(own, Modifiers::NONE, vec![menu("v")]), "End F2 v Escape");
        // ⌘ gehalten für zwei Kürzel, schon im Bild davor gedrückt, mit der Maus gewählt
        assert_eq!(run(vec![down, up.clone(), key(Key::Escape)], Modifiers::NONE, vec![menu("c"), menu("v")]), "c v Escape");
        assert_eq!(run(vec![up, key(Key::Escape)], cmd, vec![menu("v")]), "v Escape");
        assert_eq!(run(vec![key(Key::F2)], Modifiers::NONE, vec![menu("v")]), "F2 v");
    }

    #[test]
    fn every_menu_entry_works() {
        let known: Vec<&str> = crate::app::chrome::COMMANDS.iter().map(|c| c.1).collect();
        let extra = ["app.quit", "app.close", "help.about", "help.keys", "file.backstage", "find.replace", "spell.dialog", "view.map", "view.outline", "view.gantt", "view.slides", "view.titleBlock", "node.imagePick", "file.import", "help.update", "file.versions", "help.palette"];
        for items in MENUS.iter().map(|m| m.1).chain([DOCK]) {
            for it in items {
                match it {
                    Item::Key(label, accel) => assert!(key_of(accel).is_some(), "{label}: {accel}"),
                    Item::Run(label, cmd, accel) => {
                        assert!(known.contains(cmd) || extra.contains(cmd), "{label}: {cmd}");
                        if let Some(a) = accel {
                            assert!(key_of(a).is_some(), "{label}: {a}");
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn recent_entries_open_and_clear() {
        assert_eq!(recent_pick("recent/2"), Some(RecentPick::Open(2)));
        assert_eq!(recent_pick("recent/clear"), Some(RecentPick::Clear));
        assert_eq!(recent_pick("recent/more"), Some(RecentPick::More));
        assert!(recent_pick("1/2").is_none() && recent_pick("recent/x").is_none());
        assert!(item("recent/2").is_none());
    }

    /// Im Dock lässt sich alles auch ohne offene Mindmap wählen.
    #[test]
    fn the_dock_menu_offers_recent_new_and_open() {
        assert!(matches!(item("dock/0"), Some(Item::Recent)));
        assert!(matches!(item("dock/2"), Some(Item::Run(_, "window.new", _))));
        assert!(item("dock/3").is_some_and(|i| asks_first(&i)) && item("dock/4").is_none());
        let mut a = crate::app::headless::app(mindfrei_core::model::Map::new("Mitte"));
        a.remember(std::path::Path::new("/tmp/a.mm"));
        a.menu_recent(RecentPick::More);
        assert!(a.backstage == Some(crate::app::backstage::Page::Open));
    }

    #[test]
    fn copy_paste_become_clipboard_events() {
        assert_eq!(events_for("Cmd+KeyC", || None), vec![egui::Event::Copy]);
        assert_eq!(events_for("Cmd+KeyV", || Some("x".into())), vec![egui::Event::Paste("x".into())]);
        assert_eq!(events_for("Cmd+Shift+KeyS", || None).len(), 2);
        assert_eq!(item("1/0").map(|i| matches!(i, Item::Key("Neu", _))), Some(true));
    }
}
