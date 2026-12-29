//! Gründe für alle, die Mindfrei von außen steuern (MCP, Kommandozeile) und die Map nicht sehen:
//! warum ein Befehl für einen Punkt gerade nicht geht und warum einer lief, ohne etwas zu ändern.

use super::*;

impl Session {
    /// Alle Befehle und ob sie für diesen Punkt gerade gehen.
    pub fn commands(&self, target: NodeId) -> Vec<CommandInfo> {
        command_specs()
            .iter()
            .map(|c| {
                let why = self.check(c, target).err().or_else(|| self.lacking(c.id, target).map(String::from));
                CommandInfo { id: c.id, label: c.label, menu: c.menu.to_vec(), shortcut: c.shortcut, params: c.params, enabled: why.is_none(), disabled_reason: why }
            })
            .collect()
    }

    /// Was dem Punkt oder der Map für den Befehl fehlt. Beim Ausführen prüft das der Befehl selbst.
    fn lacking(&self, id: &str, at: NodeId) -> Option<&'static str> {
        let n = &self.map.nodes[at];
        let (kind, name) = id.split_once('.').unwrap_or((id, ""));
        let (ok, why) = match (kind, name) {
            ("node", "delete") if at == self.map.root => (false, "das zentrale Thema kann nicht gelöscht werden"),
            ("node", "delete") => (!(self.map.tracking() && self.map.marked_deleted(at)), crate::track::ALREADY_DELETED),
            ("track", "accept" | "reject") => return self.map.undecidable(at),
            ("table", "fromText") if n.table.is_some() => (false, "der Punkt hat schon eine Tabelle"),
            ("table", "create" | "quick" | "fromText") | ("node", "table" | "lineSpacing") => (!n.locked(), LOCKED),
            ("table", _) if n.table.is_none() => (false, "der Punkt hat keine Tabelle"),
            ("table", _) => (!n.locked(), LOCKED),
            ("image", _) if n.image.is_none() => (false, "der Punkt hat kein Bild"),
            ("image", _) => (!n.locked() || name == "save", LOCKED),
            ("node", "commentSet" | "commentResolve" | "commentRemove") => (n.has_comments(), crate::comments::NO_COMMENT),
            ("node", "openLink") => (n.link.is_some(), "der Punkt hat keinen Link"),
            ("node", "summary") | ("select", "nextLevel") => (!n.children.is_empty(), "der Punkt hat keine Unterpunkte"),
            ("kanban", "move") => (self.map.depth(at) == 2, "nur Karten (direkte Unterpunkte der Spalten) lassen sich verschieben"),
            ("task", "unlink") => (!crate::plan::entries(n).is_empty(), "die Aufgabe hat keinen Vorgänger"),
            ("task", "keepPlan") => (!crate::plan::tasks(&self.map).is_empty(), "noch keine Aufgaben mit Datum"),
            ("page", "delete") => (self.map.page_count() > 1, "die einzige Seite kann nicht gelöscht werden"),
            ("inspect", "nearby") => (self.path.is_some(), "die Map ist noch nicht gespeichert"),
            ("file", "versions" | "backup" | "restoreVersion" | "mergeVersions" | "putAwayCopy") => (self.path.is_some(), "die Map ist noch nicht gespeichert"),
            ("macro", "stop" | "discard") => (self.recorder.is_some(), "es wird gerade kein Makro aufgezeichnet"),
            _ => return None,
        };
        (!ok).then_some(why)
    }

    /// Warum hat der letzte Befehl nichts geändert? `None`, wenn er etwas geändert hat oder nur
    /// lesen sollte.
    pub fn why_unchanged(&self) -> Option<String> {
        let (id, at) = self.unchanged?;
        Some(self.idle_reason(id, at).map(String::from).unwrap_or_else(|| {
            let params = find_command(id).map_or("", |c| c.params);
            format!("es war schon so, oder ein Parameter fehlt oder heißt anders. Parameter: {params}")
        }))
    }

    /// Warum der Befehl an diesem Punkt nichts ändert, wo der Grund feststeht.
    pub(super) fn idle_reason(&self, id: &str, at: NodeId) -> Option<&'static str> {
        // Hauptäste rücken auf ihrer Seite der Zeichnung weiter, in der Gliederung stehen die Seiten gemischt
        let row = self.map.nodes.get(at).and_then(|n| n.parent).map_or(&[][..], |p| &self.map.nodes[p].children);
        Some(match id {
            "node.moveUp" if row.first() != Some(&at) => "auf seiner Seite der Zeichnung steht der Punkt schon ganz oben. Mit `list: true` rückt er in der Gliederung weiter",
            "node.moveDown" if row.last() != Some(&at) => "auf seiner Seite der Zeichnung steht der Punkt schon ganz unten. Mit `list: true` rückt er in der Gliederung weiter",
            "node.moveUp" | "node.moveTop" => "der Punkt steht schon an erster Stelle",
            "node.moveDown" | "node.moveBottom" => "der Punkt steht schon an letzter Stelle",
            "node.sortChildren" => "die Unterpunkte sind schon sortiert, oder es sind weniger als zwei",
            "kanban.sort" => "die Karten sind schon sortiert, oder es sind weniger als zwei",
            "node.attach" => "der Punkt ist kein freies Thema",
            "node.clearIcons" => "der Punkt hat keine Symbole",
            "node.resetPosition" => "hier ist nichts verschoben",
            "line.reset" => "hier ist keine Linie von Hand gebogen",
            "format.clear" => "der Punkt hat keine eigene Formatierung",
            "node.commentResolve" => "der Thread ist schon aufgelöst bzw. schon offen",
            "node.commentSet" => "der Kommentar lautet schon so",
            "comment.clear" => "hier gibt es keine (aufgelösten) Kommentare, oder die Punkte damit sind gesperrt",
            "layout.balance" => "die Hauptäste sind schon gleichmäßig verteilt",
            "view.collapseAll" => "alle Äste sind schon eingeklappt",
            "view.expandAll" => "alle Äste sind schon ausgeklappt",
            "slide.clear" => "es gibt keine eigenen Folien",
            "task.dropPlan" => "es ist kein Plan festgehalten",
            "file.embedImages" => "es gibt keine verknüpften Bilder, oder sie ließen sich nicht laden (siehe `failed`)",
            "file.restoreVersion" => "die Map ist schon auf diesem Stand",
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let mut s = Session::new(Map::new("Mitte"));
        for t in ["A", "B"] {
            s.execute("node.addChild", json!({"path": "", "text": t})).unwrap();
        }
        s
    }

    #[test]
    fn a_command_without_effect_says_why() {
        let mut s = session();
        assert_eq!(s.why_unchanged(), None, "das Anlegen hat etwas geändert");
        for (id, p, why) in [
            ("node.moveUp", json!({"path": "0"}), "erster Stelle"),
            ("node.moveDown", json!({"path": "1"}), "letzter Stelle"),
            ("node.clearIcons", json!({"path": "0"}), "keine Symbole"),
            ("view.expandAll", json!({}), "schon ausgeklappt"),
        ] {
            s.execute(id, p).unwrap();
            assert!(s.why_unchanged().unwrap().contains(why), "{id}");
        }
        // A liegt rechts, B links: In der Zeichnung ist jeder der einzige auf seiner Seite
        s.execute("node.moveDown", json!({"path": "0"})).unwrap();
        assert!(s.why_unchanged().unwrap().contains("`list: true`"));
        s.execute("node.moveDown", json!({"path": "0", "list": true})).unwrap();
        assert_eq!(s.why_unchanged(), None);
    }

    #[test]
    fn a_wrong_parameter_is_told_with_the_right_ones() {
        let mut s = session();
        s.execute("node.font", json!({"path": "0", "fett": true})).unwrap();
        assert!(s.why_unchanged().unwrap().contains("bold?"));
        s.execute("node.font", json!({"path": "0", "bold": true})).unwrap();
        assert_eq!(s.why_unchanged(), None);
        s.execute("node.font", json!({"path": "0", "bold": true})).unwrap();
        assert!(s.why_unchanged().unwrap().contains("schon so"));
    }

    #[test]
    fn reading_a_new_map_and_errors_are_no_missing_change() {
        let mut s = session();
        for (id, p) in [("inspect.map", json!({})), ("edit.copy", json!({"path": "0"})), ("file.new", json!({})), ("file.new", json!({}))] {
            s.execute(id, p).unwrap();
            assert_eq!(s.why_unchanged(), None, "{id}");
        }
        let mut s = session();
        s.execute("node.moveUp", json!({"path": "0"})).unwrap();
        s.execute("node.moveUp", json!({"path": ""})).unwrap_err();
        assert_eq!(s.why_unchanged(), None, "der Fehler nennt seinen Grund selbst");
    }

    /// Der Fehler nennt den falschen Pfad, nicht das ausgewählte zentrale Thema.
    #[test]
    fn a_topic_that_does_not_exist_is_the_reason() {
        let mut s = session();
        s.sel = s.map.root;
        assert!(s.execute("node.moveUp", json!({"path": "0/5"})).unwrap_err().contains("„0/5“ gibt es nicht"));
        assert!(s.execute("node.moveUp", json!({"find": "fehlt"})).unwrap_err().contains("„fehlt“"));
        assert!(s.execute("node.moveUp", json!({"path": ""})).unwrap_err().contains("zentrale Thema"));
    }

    /// Grund, aus dem der Befehl für diesen Punkt nicht geht.
    fn blocked(s: &Session, id: &str, path: &str) -> Option<String> {
        let at = s.resolve_path(path).unwrap();
        let c = s.commands(at).into_iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.enabled, c.disabled_reason.is_none(), "nur mit Grund ausgeschaltet");
        c.disabled_reason
    }

    #[test]
    fn the_list_says_what_works_for_a_topic() {
        let mut s = session();
        assert!(blocked(&s, "node.delete", "").unwrap().contains("zentrale Thema"));
        assert!(blocked(&s, "table.sort", "0").unwrap().contains("keine Tabelle"));
        s.execute("node.lock", json!({"path": "1"})).unwrap();
        assert_eq!(blocked(&s, "node.delete", "0"), None);
        assert_eq!(blocked(&s, "node.delete", "1").as_deref(), Some(LOCKED));
        let list = s.execute("inspect.commands", json!({"path": "1"})).unwrap();
        assert!(list.as_array().unwrap().iter().any(|c| c["id"] == "node.delete" && c["disabled_reason"] == LOCKED));
        assert!(s.execute("inspect.commands", json!({"path": "7"})).is_err());
    }

    /// Diese nennen im Fehler, was sie außer dem Punkt noch brauchen
    const NEED_MORE: [&str; 16] = [
        "edit.paste", "node.table", "node.split", "node.merge", "node.alignFree", "page.switch", "sheet.export", "spell.ignore", "spell.replaceAll", "table.case",
        "table.deleteCells", "table.insertCells", "table.moveRows", "table.quick", "table.sort", "text.format",
    ];
    /// Wörterbuch, Zeichenkern und Zotero gibt es im Test nicht
    const NOT_HERE: [&str; 3] = ["grid.align", "source.zotero", "spell.check"];

    /// Was die Liste ausschaltet, geht auch beim Ausführen nicht. Was sie anbietet, scheitert
    /// höchstens an einer fehlenden Angabe.
    #[test]
    fn the_list_agrees_with_running() {
        let build = || {
            let mut s = session();
            s.execute("node.addChild", json!({"path": "0", "text": "A1", "link": "https://example.org"})).unwrap();
            s.execute("table.create", json!({"path": "0/0", "rows": 2, "cols": 2})).unwrap();
            s.execute("node.lock", json!({"path": "1"})).unwrap();
            s
        };
        let mut bad = Vec::new();
        for c in command_specs() {
            for path in ["", "0", "0/0", "1"] {
                let mut s = build();
                s.sel = s.resolve_path(path).unwrap();
                let why = blocked(&s, c.id, path);
                let before = s.map.clone();
                let ran = s.execute(c.id, json!({"id": s.sel}));
                match (why, ran) {
                    (Some(w), Ok(_)) if s.map != before => bad.push(format!("{} {path:?} geht doch, trotz „{w}“", c.id)),
                    (None, Err(e)) if !e.contains('`') && !e.contains("fehlt") && !NEED_MORE.contains(&c.id) && !NOT_HERE.contains(&c.id) => bad.push(format!("{} {path:?} geht nicht: {e}", c.id)),
                    _ => {}
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
