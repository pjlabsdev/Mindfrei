//! Arbeiten mit der Map: Seiten, Punkte anlegen, verschieben, suchen.

use super::*;

/// Name der Seite `i` (ab 0), solange sie keinen eigenen hat, in der Sprache der Oberfläche.
pub(crate) fn unnamed_page(i: usize) -> String {
    crate::office::word("Seite {}").replace("{}", &(i + 1).to_string())
}

impl Map {
    pub fn new(root_text: &str) -> Self {
        Self { nodes: vec![Node::new(root_text)].into(), root: 0, arrows: Vec::new(), style: MapStyle::default(), page_title: String::new(), pages: Vec::new(), page_index: 0 }
    }

    /// Anzahl der Seiten (diese eingeschlossen).
    pub fn page_count(&self) -> usize {
        self.pages.len() + 1
    }

    /// Name der aktuellen Seite.
    pub fn title_of_page(&self) -> String {
        if self.page_title.trim().is_empty() { unnamed_page(self.page_index.min(self.pages.len())) } else { self.page_title.clone() }
    }

    /// Alle Seitennamen in Reihenfolge (die aktuelle an ihrer Stelle).
    pub fn page_titles(&self) -> Vec<String> {
        let mut v: Vec<String> = self.pages.iter().map(|p| p.title.clone()).collect();
        v.insert(self.page_index.min(v.len()), self.title_of_page());
        for (i, t) in v.iter_mut().enumerate() {
            if t.trim().is_empty() {
                *t = unnamed_page(i);
            }
        }
        v
    }

    /// Seite `j` (0-basiert, in Dateireihenfolge), auch die gerade offene.
    pub fn page(&self, j: usize) -> Option<&Map> {
        match j.cmp(&self.page_index.min(self.pages.len())) {
            std::cmp::Ordering::Equal => Some(self),
            std::cmp::Ordering::Less => self.pages.get(j).map(|p| &p.map),
            std::cmp::Ordering::Greater => self.pages.get(j - 1).map(|p| &p.map),
        }
    }

    /// Seite und Punkt mit dieser Kennung, zuerst auf der offenen Seite, sonst auf einer anderen.
    pub fn topic_by_uid(&self, uid: &str) -> Option<(usize, NodeId)> {
        crate::links::topic_on(&crate::compare::pages(self), self.page_index.min(self.pages.len()), uid)
    }

    /// Wie [`Map::page`], zum Ändern.
    pub fn page_mut(&mut self, j: usize) -> Option<&mut Map> {
        match j.cmp(&self.page_index.min(self.pages.len())) {
            std::cmp::Ordering::Equal => Some(self),
            std::cmp::Ordering::Less => self.pages.get_mut(j).map(|p| &mut p.map),
            std::cmp::Ordering::Greater => self.pages.get_mut(j - 1).map(|p| &mut p.map),
        }
    }

    /// Nummern der Seiten, für die etwas gilt: mit `all` alle in ihrer Reihenfolge, sonst nur die offene.
    pub fn page_range(&self, all: bool) -> std::ops::Range<usize> {
        let at = self.page_index.min(self.pages.len());
        if all { 0..self.page_count() } else { at..at + 1 }
    }

    /// Wechselt zur Seite `j` (0-basiert, in Dateireihenfolge).
    pub fn switch_page(&mut self, j: usize) -> Result<(), String> {
        let n = self.page_count();
        if j >= n {
            return Err(format!("Seite {} gibt es nicht ({n} Seiten)", j.saturating_add(1)));
        }
        let at = self.page_index.min(self.pages.len());
        if j == at {
            return Ok(());
        }
        let title = self.title_of_page();
        let mut pages = std::mem::take(&mut self.pages);
        self.page_title.clear();
        let target = if j < at { j } else { j - 1 };
        let next = pages.remove(target);
        let old = std::mem::replace(self, next.map);
        pages.insert(if j < at { at - 1 } else { at }, Page { title, map: old });
        self.page_title = next.title;
        self.pages = pages;
        self.page_index = j;
        Ok(())
    }

    /// Lage eines Punkts als Pfad („2/1“ = 3. Hauptast, dessen 2. Unterpunkt).
    pub fn path_of(&self, id: NodeId) -> String {
        let mut parts = Vec::new();
        let mut cur = id;
        while let Some(p) = self.nodes[cur].parent {
            parts.push(self.nodes[p].children.iter().position(|&c| c == cur).unwrap_or(0).to_string());
            cur = p;
        }
        parts.reverse();
        parts.join("/")
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    /// Tiefste Ebene (ohne Rekursion).
    pub fn max_depth(&self) -> usize {
        let mut best = 0;
        let mut stack = vec![(self.root, 0usize)];
        while let Some((id, d)) = stack.pop() {
            best = best.max(d);
            stack.extend(self.nodes[id].children.iter().map(|&c| (c, d + 1)));
        }
        best
    }

    /// Fehler, wenn die Map tiefer verschachtelt ist, als Layout und Export sicher verarbeiten.
    pub fn check_depth(&self) -> Result<(), String> {
        let d = self.max_depth();
        if d > MAX_DEPTH {
            Err(format!("Die Map ist {d} Ebenen tief verschachtelt – Mindfrei verarbeitet höchstens {MAX_DEPTH} Ebenen."))
        } else {
            Ok(())
        }
    }

    /// Ist der Text eines Punkts auf Ebene `depth` fett? Zentrales Thema und Hauptäste sind es von
    /// sich aus (außer bei Designvorlagen, die keine fette Schrift setzen).
    pub fn is_bold(&self, id: NodeId, depth: usize) -> bool {
        let n = &self.nodes[id];
        n.bold || (depth <= 1 && self.style.design.is_none() && !n.not_bold)
    }

    pub fn set_bold(&mut self, id: NodeId, bold: bool) {
        let top = self.depth(id) <= 1;
        let n = &mut self.nodes[id];
        n.bold = bold;
        n.not_bold = !bold && top;
    }

    pub fn depth(&self, mut id: NodeId) -> usize {
        let mut d = 0;
        while let Some(p) = self.nodes[id].parent {
            id = p;
            d += 1;
        }
        d
    }

    /// Hauptast (Kind der Wurzel), zu dem ein Knoten gehört.
    pub fn branch_of(&self, mut id: NodeId) -> Option<NodeId> {
        if id == self.root {
            return None;
        }
        while let Some(p) = self.nodes[id].parent {
            if p == self.root {
                return Some(id);
            }
            id = p;
        }
        None
    }

    pub fn side_of(&self, id: NodeId) -> Side {
        self.branch_of(id).map(|b| self.nodes[b].side).unwrap_or(Side::Right)
    }

    /// Fügt ein Kind ans Ende an. Neue Hauptäste kommen auf die schwächer besetzte Seite.
    pub fn add_child(&mut self, parent: NodeId, text: &str) -> NodeId {
        let mut n = Node::new(text);
        n.parent = Some(parent);
        if parent == self.root {
            let (l, r) = self.nodes[self.root]
                .children
                .iter()
                .fold((0, 0), |(l, r), &c| match self.nodes[c].side {
                    Side::Left => (l + 1, r),
                    Side::Right => (l, r + 1),
                });
            n.side = if l < r { Side::Left } else { Side::Right };
        }
        let id = self.nodes.len();
        self.nodes.push(n);
        self.nodes[parent].children.push(id);
        self.nodes[parent].folded = false;
        id
    }

    /// Fügt einen Geschwisterknoten direkt nach `after` ein.
    pub fn add_sibling(&mut self, after: NodeId, text: &str) -> Option<NodeId> {
        let parent = self.nodes[after].parent?;
        let mut n = Node::new(text);
        n.parent = Some(parent);
        n.side = self.nodes[after].side;
        let id = self.nodes.len();
        self.nodes.push(n);
        let pos = self.nodes[parent].children.iter().position(|&c| c == after).unwrap_or(0);
        self.nodes[parent].children.insert(pos + 1, id);
        Some(id)
    }

    /// Entfernt einen Knoten samt Unterbaum. Liefert den Knoten, der danach ausgewählt werden soll.
    pub fn remove(&mut self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes[id].parent?;
        let siblings = &mut self.nodes[parent].children;
        let pos = siblings.iter().position(|&c| c == id)?;
        siblings.remove(pos);
        let next = if siblings.is_empty() {
            parent
        } else {
            siblings[pos.min(siblings.len() - 1)]
        };
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            self.nodes[n].alive = false;
            stack.extend(self.nodes[n].children.iter().copied());
        }
        let nodes = &self.nodes;
        self.arrows.retain(|a| nodes[a.from].alive && nodes[a.to].alive);
        Some(next)
    }

    /// Verschiebt einen Knoten innerhalb seiner Geschwister um `delta`.
    pub fn move_within(&mut self, id: NodeId, delta: i32) {
        let Some(parent) = self.nodes[id].parent else { return };
        let ch = &mut self.nodes[parent].children;
        let Some(pos) = ch.iter().position(|&c| c == id) else { return };
        let new = (pos as i32 + delta).clamp(0, ch.len() as i32 - 1) as usize;
        if new != pos {
            ch.remove(pos);
            ch.insert(new, id);
        }
    }

    /// Geschwister, die in der Zeichnung mit `id` in einer Reihe stehen (samt `id`): Hauptäste
    /// nur mit denen auf derselben Seite, freie Themen nur mit freien.
    pub fn row_of(&self, id: NodeId) -> Vec<NodeId> {
        let me = &self.nodes[id];
        let Some(parent) = me.parent else { return Vec::new() };
        let main = parent == self.root;
        let sides = main && self.style.layout.two_sided();
        let same = |n: &Node| !main || n.free.is_some() == me.free.is_some() && (!sides || n.side == me.side);
        self.nodes[parent].children.iter().copied().filter(|&c| same(&self.nodes[c])).collect()
    }

    /// Rückt einen Knoten in seiner Reihe (siehe `row_of`) um einen Platz vor oder zurück.
    pub fn step_in_row(&mut self, id: NodeId, forward: bool) {
        let row = self.row_of(id);
        let Some(pos) = row.iter().position(|&c| c == id) else { return };
        let next = if forward { row.get(pos + 1) } else { pos.checked_sub(1).and_then(|p| row.get(p)) };
        let (Some(&next), Some(parent)) = (next, self.nodes[id].parent) else { return };
        // die beiden tauschen: Was dazwischen auf der anderen Seite steht, behält in der Gliederung seinen Platz
        let kids = &mut self.nodes[parent].children;
        if let (Some(a), Some(b)) = (kids.iter().position(|&c| c == id), kids.iter().position(|&c| c == next)) {
            kids.swap(a, b);
        }
    }

    /// Hängt einen Knoten an einen neuen Elternknoten (Drag & Drop).
    pub fn reparent(&mut self, id: NodeId, new_parent: NodeId) -> bool {
        let ok = |n: NodeId| n < self.nodes.len() && self.nodes[n].alive;
        if !ok(id) || !ok(new_parent) || id == self.root || id == new_parent || self.is_ancestor(id, new_parent) {
            return false;
        }
        let Some(old) = self.nodes[id].parent else { return false };
        self.nodes[old].children.retain(|&c| c != id);
        self.nodes[id].parent = Some(new_parent);
        self.nodes[new_parent].children.push(id);
        self.nodes[new_parent].folded = false;
        true
    }

    pub fn is_ancestor(&self, anc: NodeId, mut id: NodeId) -> bool {
        while let Some(p) = self.nodes[id].parent {
            if p == anc {
                return true;
            }
            id = p;
        }
        false
    }

    /// Alle lebenden Knoten in Vorordnung.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(n) = stack.pop() {
            out.push(n);
            for &c in self.nodes[n].children.iter().rev() {
                stack.push(c);
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.preorder().len()
    }

    /// Kompaktiert die Arena (entfernt gelöschte Knoten). Liefert eine Abbildung alt → neu.
    pub fn compact(&mut self) -> Vec<Option<NodeId>> {
        let order = self.preorder();
        let mut map = vec![None; self.nodes.len()];
        for (new, &old) in order.iter().enumerate() {
            map[old] = Some(new);
        }
        let mut nodes = Vec::with_capacity(order.len());
        for &old in &order {
            let mut n = self.nodes[old].clone();
            n.parent = n.parent.and_then(|p| map[p]);
            n.children = n.children.iter().filter_map(|&c| map[c]).collect();
            nodes.push(n);
        }
        self.nodes = nodes.into();
        self.root = 0;
        self.arrows = self
            .arrows
            .iter()
            .filter_map(|a| Some(Arrow { from: map.get(a.from).copied().flatten()?, to: map.get(a.to).copied().flatten()?, ..a.clone() }))
            .collect();
        map
    }

    /// Hauptäste, die nicht frei schweben.
    pub fn attached_children(&self, id: NodeId) -> Vec<NodeId> {
        self.nodes[id].children.iter().copied().filter(|&c| self.nodes[c].free.is_none()).collect()
    }

    /// Nummer eines Punkts wie „2.1.3“ (freie Themen und das zentrale Thema haben keine).
    pub fn number(&self, id: NodeId) -> Option<String> {
        let mut parts = Vec::new();
        let mut cur = id;
        while let Some(p) = self.nodes[cur].parent {
            if self.nodes[cur].free.is_some() {
                return None;
            }
            let sibs = if p == self.root { self.attached_children(p) } else { self.nodes[p].children.clone() };
            parts.push(sibs.iter().position(|&c| c == cur)? + 1);
            cur = p;
        }
        if parts.is_empty() {
            return None;
        }
        parts.reverse();
        Some(parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("."))
    }

    /// Eindeutige Kennung für die Datei (ID_…), bei Bedarf neu vergeben. Sie hängt an einer Zufallszahl
    /// dieses Programmlaufs: Zwei Rechner vergeben nie dieselbe für verschiedene Punkte.
    pub fn ensure_uid(&mut self, id: NodeId) -> String {
        if self.nodes[id].uid.is_empty() {
            let salt = run_salt();
            // auch keine, die ein Punkt einer anderen Seite trägt: Dieselben Punkte auf zwei neuen Seiten ergäben sie
            let taken = |c: &String| self.nodes.iter().chain(self.pages.iter().flat_map(|p| p.map.nodes.iter())).any(|x| x.uid == *c);
            let uid = (0..).map(|n| self.uid_for(id, salt, n)).find(|c| !taken(c));
            self.nodes[id].uid = uid.unwrap_or_default();
        }
        self.nodes[id].uid.clone()
    }

    fn uid_for(&self, id: NodeId, salt: u64, n: u64) -> String {
        let above = self.nodes[id].parent.map_or("", |p| self.nodes[p].uid.as_str());
        let h = crate::merge::hash(&[&salt.to_le_bytes(), &(id as u64).to_le_bytes(), &n.to_le_bytes(), above.as_bytes(), self.nodes[id].text.as_bytes()]);
        // Freeplane vergibt Zahlen; so viele Stellen liest auch jedes andere Programm genau
        format!("ID_{}", h >> 11)
    }

    /// Gibt jedem Punkt aller Seiten eine eigene Kennung.
    pub fn name_nodes(&mut self) {
        self.fill_uids(run_salt());
    }

    /// Wie [`Map::name_nodes`], mit vorgegebener Zahl: Dieselbe Datei ergibt überall dieselben Kennungen.
    pub(crate) fn fill_uids(&mut self, salt: u64) {
        let all = std::iter::once(&self.nodes).chain(self.pages.iter().map(|p| &p.map.nodes));
        let mut taken = all.flat_map(|n| n.iter()).map(|n| n.uid.clone()).collect();
        self.fill_uids_among(salt, &mut taken);
    }

    /// `taken`: Kennungen aller Seiten, keine davon wird neu vergeben.
    fn fill_uids_among(&mut self, salt: u64, taken: &mut std::collections::HashSet<String>) {
        let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
        // auch entfernte Punkte tragen ihre Kennung weiter, Rückgängig holt sie zurück
        let gone: std::collections::HashSet<String> = self.nodes.iter().filter(|n| !n.alive).map(|n| n.uid.clone()).collect();
        for id in self.preorder() {
            if self.nodes[id].uid.is_empty() || used.contains(&self.nodes[id].uid) {
                let uid = (0..).map(|n| self.uid_for(id, salt, n)).find(|c| !used.contains(c) && !gone.contains(c) && !taken.contains(c));
                self.nodes[id].uid = uid.unwrap_or_default();
                taken.insert(self.nodes[id].uid.clone());
            }
            used.insert(self.nodes[id].uid.clone());
        }
        for (i, p) in self.pages.iter_mut().enumerate() {
            p.map.fill_uids_among(salt.wrapping_add(i as u64 + 1), taken);
        }
    }

    /// Sortiert die Unterpunkte alphabetisch, mit `desc` von Z bis A.
    pub fn sort_children(&mut self, id: NodeId, desc: bool) {
        let mut ch = self.nodes[id].children.clone();
        if desc {
            ch.sort_by_cached_key(|&c| std::cmp::Reverse(crate::sorting::key(&self.nodes[c].text)));
        } else {
            ch.sort_by_cached_key(|&c| crate::sorting::key(&self.nodes[c].text));
        }
        self.nodes[id].children = ch;
    }

    /// Wie `sort_children`, aber nur die Unterpunkte `only`, an den Stellen, die sie zusammen einnehmen.
    pub fn sort_some(&mut self, id: NodeId, only: &[NodeId], desc: bool) {
        let old = self.nodes[id].children.clone();
        self.sort_children(id, desc);
        let mut sorted = std::mem::take(&mut self.nodes[id].children).into_iter().filter(|c| only.contains(c));
        self.nodes[id].children = old.into_iter().map(|c| if only.contains(&c) { sorted.next().unwrap_or(c) } else { c }).collect();
    }

    /// Verteilt die Hauptäste gleichmäßig auf beide Seiten.
    pub fn balance(&mut self) {
        for (c, side) in self.even_sides() {
            self.nodes[c].side = side;
        }
    }

    /// Liegen die Hauptäste schon so, wie `balance` sie verteilt?
    pub fn balanced(&self) -> bool {
        self.even_sides().iter().all(|&(c, side)| self.nodes[c].side == side)
    }

    fn even_sides(&self) -> Vec<(NodeId, Side)> {
        let kids = self.attached_children(self.root);
        let half = kids.len().div_ceil(2);
        kids.into_iter().enumerate().map(|(i, c)| (c, if i < half { Side::Right } else { Side::Left })).collect()
    }

    pub fn find(&self, query: &str) -> Vec<NodeId> {
        let mut ids: Vec<NodeId> = self.search(query).into_iter().map(|h| h.id).collect();
        ids.dedup();
        ids
    }
}

/// Zufallszahl dieses Programmlaufs
fn run_salt() -> u64 {
    static SALT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SALT.get_or_init(crate::merge::random)
}

/// Größte Verschiebung der ganzen Map
const SHIFT_MAX: f32 = 1.0e6;

impl Map {
    /// Verschiebung der ganzen Map auf der Arbeitsfläche.
    pub fn shift(&self) -> (f32, f32) {
        let mut it = self.nodes[self.root].prop(P_MAP_SHIFT).unwrap_or_default().split_whitespace().map(|v| v.parse::<f32>().ok().filter(|x| x.is_finite()));
        match (it.next().flatten(), it.next().flatten()) {
            (Some(x), Some(y)) => (x.clamp(-SHIFT_MAX, SHIFT_MAX), y.clamp(-SHIFT_MAX, SHIFT_MAX)),
            _ => (0.0, 0.0),
        }
    }

    pub fn set_shift(&mut self, (x, y): (f32, f32)) {
        let v = (x.abs() >= 0.5 || y.abs() >= 0.5).then(|| format!("{:.1} {:.1}", x.clamp(-SHIFT_MAX, SHIFT_MAX), y.clamp(-SHIFT_MAX, SHIFT_MAX)));
        let root = self.root;
        self.nodes[root].set_prop(P_MAP_SHIFT, v.as_deref());
    }

    /// Verschiebt die ganze Map um `d`; Blatt und Raster bleiben liegen.
    pub fn move_all(&mut self, d: (f32, f32)) {
        let (x, y) = self.shift();
        self.set_shift((x + d.0, y + d.1));
    }
}
