//! Befehle auf der Gliederung mit Rückgängig/Wiederholen (Java: `action.actions.commands`,
//! `UndoManager`, `OutlineController`).
//!
//! Jeder Befehl besteht aus Schritten „Knoten von A nach B“. Ein neuer Knoten kommt aus einem
//! Zwischenlager, ein gelöschter wandert dorthin. Rückgängig führt die Schritte umgekehrt aus.
//! Weil Knoten dabei ihre Kennung behalten, bleiben spätere Textänderungen erhalten.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::model::{NodeId, OutlineNode, Project, MAX_LEVEL};

/// Position eines Knotens: Eltern-ID und Index.
type Slot = (NodeId, usize);

#[derive(Debug, Clone)]
struct Step {
    node: NodeId,
    from: Option<Slot>,
    to: Option<Slot>,
}

#[derive(Debug, Clone)]
struct Record {
    steps: Vec<Step>,
    /// Auswahl nach dem Ausführen bzw. Wiederholen.
    selection_after: Vec<NodeId>,
    /// Auswahl nach dem Rückgängigmachen.
    selection_after_undo: Vec<NodeId>,
    undo_status: Option<String>,
}

/// Was die Oberfläche nach einem Befehl tun soll.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Ob sich die Gliederung geändert hat.
    pub changed: bool,
    /// Neue Auswahl; `None` lässt die Auswahl unverändert.
    pub selection: Option<Vec<NodeId>>,
    /// Knoten, deren Titel sofort bearbeitet werden soll.
    pub edit: Option<NodeId>,
    /// Knoten, die samt Teilbaum aufgeklappt werden sollen.
    pub expand: Vec<NodeId>,
    /// Text für die Statusleiste.
    pub status: Option<String>,
}

/// Verlauf für Rückgängig/Wiederholen.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Record>,
    redo: Vec<Record>,
    limbo: HashMap<NodeId, OutlineNode>,
    next_id: NodeId,
}

impl History {
    pub fn new(project: &Project) -> Self {
        History {
            next_id: project.next_node_id(),
            ..Default::default()
        }
    }

    /// Leert den Verlauf (Behebung ADR-003: nach Neu/Öffnen).
    pub fn reset(&mut self, project: &Project) {
        *self = History::new(project);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn fresh_id(&mut self) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Vergibt einem eingefügten Teilbaum neue Kennungen.
    fn assign(&mut self, node: &mut OutlineNode) {
        node.id = self.fresh_id();
        for c in &mut node.children {
            self.assign(c);
        }
    }

    fn apply(&mut self, project: &mut Project, step: &Step) {
        let node = match step.from {
            Some(_) => detach(&mut project.root, step.node),
            None => self.limbo.remove(&step.node),
        };
        let Some(node) = node else { return };
        match step.to {
            Some((parent, index)) => {
                if let Some(p) = project.root.find_mut(parent) {
                    let index = index.min(p.children.len());
                    p.children.insert(index, node);
                }
            }
            None => {
                self.limbo.insert(node.id, node);
            }
        }
    }

    fn run(&mut self, project: &mut Project, steps: Vec<Step>) -> Vec<Step> {
        // Die Ausgangsposition wird beim Ausführen bestimmt, damit Rückgängig exakt passt.
        let mut done = Vec::new();
        for mut s in steps {
            if s.from.is_some() {
                s.from = position(&project.root, s.node);
                if s.from.is_none() {
                    continue;
                }
            }
            self.apply(project, &s);
            done.push(s);
        }
        done
    }

    fn commit(&mut self, record: Record) {
        self.undo.push(record);
        self.redo.clear();
    }

    pub fn undo(&mut self, project: &mut Project) -> Outcome {
        let Some(record) = self.undo.pop() else {
            return Outcome::default();
        };
        for s in record.steps.iter().rev() {
            let inverse = Step {
                node: s.node,
                from: s.to,
                to: s.from,
            };
            self.apply(project, &inverse);
        }
        let outcome = Outcome {
            changed: true,
            selection: Some(record.selection_after_undo.clone()),
            expand: record
                .steps
                .iter()
                .filter(|s| s.from.is_some())
                .map(|s| s.node)
                .collect(),
            status: record.undo_status.clone(),
            edit: None,
        };
        self.redo.push(record);
        outcome
    }

    pub fn redo(&mut self, project: &mut Project) -> Outcome {
        let Some(record) = self.redo.pop() else {
            return Outcome::default();
        };
        for s in &record.steps {
            self.apply(project, s);
        }
        let outcome = Outcome {
            changed: true,
            selection: Some(record.selection_after.clone()),
            expand: Vec::new(),
            status: None,
            edit: None,
        };
        self.undo.push(record);
        outcome
    }

    // ── Befehle ──────────────────────────────────────────────────────────────

    fn insert_new(
        &mut self,
        project: &mut Project,
        parent: NodeId,
        index: usize,
        title: &str,
        selection: &[NodeId],
    ) -> Outcome {
        let id = self.fresh_id();
        self.limbo.insert(id, OutlineNode::new(id, title));
        let steps = self.run(
            project,
            vec![Step {
                node: id,
                from: None,
                to: Some((parent, index)),
            }],
        );
        self.commit(Record {
            steps,
            selection_after: vec![id],
            selection_after_undo: selection.to_vec(),
            undo_status: None,
        });
        Outcome {
            changed: true,
            selection: Some(vec![id]),
            edit: Some(id),
            expand: vec![parent],
            status: None,
        }
    }

    /// „Neuer Root-Eintrag“: am Ende der obersten Ebene.
    pub fn new_root_entry(&mut self, project: &mut Project, selection: &[NodeId]) -> Outcome {
        let root = project.root.id;
        let index = project.root.children.len();
        self.insert_new(project, root, index, "Neuer Eintrag", selection)
    }

    /// „Neuer Eintrag“: Geschwister hinter dem gewählten Eintrag.
    pub fn new_entry(&mut self, project: &mut Project, selection: &[NodeId]) -> Outcome {
        let selected = selection
            .last()
            .copied()
            .filter(|id| *id != project.root.id);
        let (parent, index) = match selected.and_then(|s| position(&project.root, s)) {
            Some((parent, index)) => (parent, index + 1),
            None => (project.root.id, project.root.children.len()),
        };
        self.insert_new(project, parent, index, "Neuer Eintrag", selection)
    }

    pub fn can_add_child(project: &Project, selection: &[NodeId]) -> bool {
        let parent = selection.last().copied().unwrap_or(project.root.id);
        project.root.level_of(parent).is_none_or(|l| l < MAX_LEVEL)
    }

    /// „Neuer Untereintrag“: letztes Kind des gewählten Eintrags (höchstens Ebene 3).
    pub fn new_child_entry(&mut self, project: &mut Project, selection: &[NodeId]) -> Outcome {
        if !Self::can_add_child(project, selection) {
            return Outcome {
                status: Some("Zu viele Ebenen (maximal 3 zugelassen)".into()),
                ..Default::default()
            };
        }
        let parent = selection
            .last()
            .copied()
            .filter(|id| project.root.find(*id).is_some())
            .unwrap_or(project.root.id);
        let index = project
            .root
            .find(parent)
            .map(|p| p.children.len())
            .unwrap_or(0);
        self.insert_new(project, parent, index, "Neuer Unterknoten", selection)
    }

    /// Löschen der gewählten Einträge (Java: `DeleteEntryCommand`).
    pub fn delete(
        &mut self,
        project: &mut Project,
        selection: &[NodeId],
        select_after_delete: bool,
    ) -> Outcome {
        let selected: Vec<NodeId> = selection
            .iter()
            .copied()
            .filter(|id| *id != project.root.id)
            .collect();
        let top = top_level(&project.root, &selected);
        if top.is_empty() {
            return Outcome::default();
        }
        let mut order: Vec<(NodeId, Slot)> = top
            .iter()
            .filter_map(|id| position(&project.root, *id).map(|p| (*id, p)))
            .collect();
        // Java löscht nach absteigendem Index.
        order.sort_by_key(|b| std::cmp::Reverse(b.1 .1));
        let smallest = *order.last().unwrap();
        let steps = order
            .iter()
            .map(|(id, _)| Step {
                node: *id,
                from: Some((0, 0)),
                to: None,
            })
            .collect();
        let steps = self.run(project, steps);
        let count = steps.len();

        let mut new_selection = Vec::new();
        if select_after_delete {
            let (parent_id, index) = smallest.1;
            if let Some(parent) = project.root.find(parent_id) {
                if index >= 1 && index - 1 < parent.children.len() {
                    new_selection.push(parent.children[index - 1].id);
                } else if let Some(first) = parent.children.first() {
                    new_selection.push(first.id);
                } else if parent_id != project.root.id {
                    new_selection.push(parent_id);
                }
            }
        }
        self.commit(Record {
            steps,
            selection_after: new_selection.clone(),
            selection_after_undo: selected.clone(),
            undo_status: Some("Löschen rückgängig gemacht".into()),
        });
        Outcome {
            changed: true,
            selection: Some(new_selection),
            edit: None,
            expand: Vec::new(),
            status: Some(format!("{count} Einträge gelöscht")),
        }
    }

    pub fn can_promote(project: &Project, selection: &[NodeId]) -> bool {
        selection
            .last()
            .and_then(|id| position(&project.root, *id))
            .is_some_and(|(parent, _)| parent != project.root.id)
    }

    /// Ausrücken (Java: `PromoteEntryCommand`): hinter den bisherigen Elternknoten.
    pub fn promote(&mut self, project: &mut Project, selection: &[NodeId]) -> Outcome {
        if !Self::can_promote(project, selection) {
            return Outcome::default();
        }
        let id = *selection.last().unwrap();
        let (parent, _) = position(&project.root, id).unwrap();
        let (grand, parent_index) = position(&project.root, parent).unwrap();
        self.move_one(project, id, (grand, parent_index + 1))
    }

    pub fn can_demote(project: &Project, selection: &[NodeId]) -> bool {
        let Some(id) = selection.last() else {
            return false;
        };
        let Some((_, index)) = position(&project.root, *id) else {
            return false;
        };
        if index == 0 {
            return false;
        }
        let level = project.root.level_of(*id).unwrap_or(0);
        let depth = project
            .root
            .find(*id)
            .map(OutlineNode::relative_depth)
            .unwrap_or(0);
        level + depth < MAX_LEVEL
    }

    /// Einrücken (Java: `DemoteEntryCommand`): letztes Kind des vorherigen Geschwisters.
    pub fn demote(&mut self, project: &mut Project, selection: &[NodeId]) -> Outcome {
        if !Self::can_demote(project, selection) {
            return Outcome::default();
        }
        let id = *selection.last().unwrap();
        let (parent, index) = position(&project.root, id).unwrap();
        let sibling = project.root.find(parent).unwrap().children[index - 1].id;
        let end = project.root.find(sibling).unwrap().children.len();
        let mut outcome = self.move_one(project, id, (sibling, end));
        outcome.expand = vec![sibling];
        outcome
    }

    fn move_one(&mut self, project: &mut Project, id: NodeId, to: Slot) -> Outcome {
        let steps = self.run(
            project,
            vec![Step {
                node: id,
                from: Some((0, 0)),
                to: Some(to),
            }],
        );
        self.commit(Record {
            steps,
            selection_after: vec![id],
            selection_after_undo: vec![id],
            undo_status: None,
        });
        Outcome {
            changed: true,
            selection: Some(vec![id]),
            edit: None,
            expand: Vec::new(),
            status: None,
        }
    }

    /// Verschieben per Drag & Drop (Java: `OutlineTransferHandler` + `MoveEntryCommand`).
    pub fn move_nodes(
        &mut self,
        project: &mut Project,
        nodes: &[NodeId],
        target: NodeId,
        drop_index: Option<usize>,
    ) -> Outcome {
        let Some(target_node) = project.root.find(target) else {
            return Outcome::default();
        };
        let target_level = project.root.level_of(target).unwrap_or(0);
        let child_count = target_node.children.len();
        // Knoten, die Vorfahren des Ziels sind (oder das Ziel selbst), können nicht hinein.
        let ancestors = ancestors_of(&project.root, target);
        let candidates: Vec<NodeId> = nodes
            .iter()
            .copied()
            .filter(|id| *id != project.root.id && *id != target && !ancestors.contains(id))
            .filter(|id| project.root.find(*id).is_some())
            .collect();
        let height = candidates
            .iter()
            .filter_map(|id| project.root.find(*id))
            .map(OutlineNode::relative_depth)
            .max()
            .unwrap_or(0);
        if height + target_level > MAX_LEVEL - 1 {
            return Outcome {
                status: Some("Zu viele Ebenen (maximal 3 zugelassen)".into()),
                ..Default::default()
            };
        }
        let moving = top_level(&project.root, &candidates);
        if moving.is_empty() {
            return Outcome::default();
        }
        let index = drop_index.unwrap_or(child_count).min(child_count);
        let old: Vec<Slot> = moving
            .iter()
            .map(|id| position(&project.root, *id).unwrap())
            .collect();
        let shift = old
            .iter()
            .filter(|(p, i)| *p == target && *i < index)
            .count();
        let insert_index = index - shift;
        let has_effect = old
            .iter()
            .enumerate()
            .any(|(i, (p, idx))| *p != target || *idx != insert_index + i);
        if !has_effect {
            return Outcome::default();
        }
        // Erst alle herausnehmen (ins Zwischenlager), dann der Reihe nach einfügen.
        let mut steps: Vec<Step> = moving
            .iter()
            .map(|id| Step {
                node: *id,
                from: Some((0, 0)),
                to: None,
            })
            .collect();
        steps.extend(moving.iter().enumerate().map(|(i, id)| Step {
            node: *id,
            from: None,
            to: Some((target, insert_index + i)),
        }));
        let steps = self.run(project, steps);
        self.commit(Record {
            steps,
            selection_after: moving.clone(),
            selection_after_undo: moving.clone(),
            undo_status: Some("Drag&Drop Rückgängig gemacht".into()),
        });
        Outcome {
            changed: true,
            selection: Some(moving),
            edit: None,
            // Nur beim Drop *auf* einen Eintrag wird er aufgeklappt, damit die verschobenen
            // Einträge sichtbar sind. Beim Einfügen zwischen Einträgen bleibt alles, wie es ist.
            expand: if drop_index.is_none() {
                vec![target]
            } else {
                Vec::new()
            },
            status: None,
        }
    }

    /// Einfügen aus der Zwischenablage (Java: `PasteCommand`).
    pub fn paste(
        &mut self,
        project: &mut Project,
        mut nodes: Vec<OutlineNode>,
        selection: &[NodeId],
    ) -> Outcome {
        if nodes.is_empty() {
            return Outcome::default();
        }
        let fits = |project: &Project, parent: NodeId| {
            let level = project.root.level_of(parent).unwrap_or(0);
            nodes
                .iter()
                .all(|n| level + 1 + n.relative_depth() <= MAX_LEVEL)
        };
        let mut parent = selection
            .last()
            .copied()
            .filter(|id| project.root.find(*id).is_some())
            .unwrap_or(project.root.id);
        if !fits(project, parent) {
            parent = project.root.id;
            if !fits(project, parent) {
                return Outcome {
                    status: Some(
                        "Zu viele Ebenen (maximal 3 zugelassen), es wurde nichts eingefügt".into(),
                    ),
                    ..Default::default()
                };
            }
        }
        let start = project
            .root
            .find(parent)
            .map(|p| p.children.len())
            .unwrap_or(0);
        let mut ids = Vec::new();
        for n in &mut nodes {
            self.assign(n);
            ids.push(n.id);
        }
        let mut steps = Vec::new();
        for (i, n) in nodes.into_iter().enumerate() {
            steps.push(Step {
                node: n.id,
                from: None,
                to: Some((parent, start + i)),
            });
            self.limbo.insert(n.id, n);
        }
        let steps = self.run(project, steps);
        self.commit(Record {
            steps,
            selection_after: ids.clone(),
            selection_after_undo: selection.to_vec(),
            undo_status: None,
        });
        let mut expand = vec![parent];
        expand.extend(ids.iter().copied());
        Outcome {
            changed: true,
            selection: Some(ids),
            edit: None,
            expand,
            status: None,
        }
    }
}

/// Eltern-ID und Index eines Knotens.
pub fn position(root: &OutlineNode, id: NodeId) -> Option<Slot> {
    root.parent_of(id)
}

fn detach(root: &mut OutlineNode, id: NodeId) -> Option<OutlineNode> {
    let (parent, index) = root.parent_of(id)?;
    let p = root.find_mut(parent)?;
    Some(p.children.remove(index))
}

fn ancestors_of(root: &OutlineNode, id: NodeId) -> HashSet<NodeId> {
    let mut out = HashSet::new();
    let mut current = id;
    while let Some((parent, _)) = root.parent_of(current) {
        out.insert(parent);
        current = parent;
    }
    out
}

/// Gewählte Knoten ohne gewählten Vorfahren, in Vorordnung (Java: `getTopLevelSelection`).
pub fn top_level(root: &OutlineNode, selected: &[NodeId]) -> Vec<NodeId> {
    let set: HashSet<NodeId> = selected.iter().copied().collect();
    root.preorder()
        .into_iter()
        .map(|n| n.id)
        .filter(|id| set.contains(id) && ancestors_of(root, *id).is_disjoint(&set))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(n: &OutlineNode) -> String {
        if n.children.is_empty() {
            return n.title.clone();
        }
        let inner: Vec<String> = n.children.iter().map(titles).collect();
        format!("{}({})", n.title, inner.join(","))
    }

    fn project() -> Project {
        // R(A(A1,A2),B)
        let mut p = Project::new("R");
        let mut a = OutlineNode::new(0, "A");
        a.children.push(OutlineNode::new(0, "A1"));
        a.children.push(OutlineNode::new(0, "A2"));
        p.root.children.push(a);
        p.root.children.push(OutlineNode::new(0, "B"));
        p.renumber();
        p
    }

    fn id(p: &Project, title: &str) -> NodeId {
        p.root
            .preorder()
            .into_iter()
            .find(|n| n.title == title)
            .unwrap()
            .id
    }

    #[test]
    fn new_entries_and_undo_redo() {
        let mut p = project();
        let mut h = History::new(&p);
        let a1 = id(&p, "A1");
        let out = h.new_entry(&mut p, &[a1]);
        assert_eq!(titles(&p.root), "R(A(A1,Neuer Eintrag,A2),B)");
        assert_eq!(out.edit, out.selection.as_ref().unwrap().first().copied());
        h.new_child_entry(&mut p, &[a1]);
        assert_eq!(
            titles(&p.root),
            "R(A(A1(Neuer Unterknoten),Neuer Eintrag,A2),B)"
        );
        h.new_root_entry(&mut p, &[]);
        assert_eq!(
            titles(&p.root),
            "R(A(A1(Neuer Unterknoten),Neuer Eintrag,A2),B,Neuer Eintrag)"
        );
        h.undo(&mut p);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(titles(&p.root), "R(A(A1,A2),B)");
        h.redo(&mut p);
        assert_eq!(titles(&p.root), "R(A(A1,Neuer Eintrag,A2),B)");
    }

    #[test]
    fn max_three_levels() {
        let mut p = project();
        let mut h = History::new(&p);
        let a1 = id(&p, "A1");
        h.new_child_entry(&mut p, &[a1]);
        let deep = id(&p, "Neuer Unterknoten");
        let out = h.new_child_entry(&mut p, &[deep]);
        assert!(!out.changed);
        // A2 (Ebene 2) darf unter A1 (wird Ebene 3), aber nicht unter einen Knoten der Ebene 3.
        assert!(History::can_demote(&p, &[id(&p, "A2")]));
        assert!(!History::can_add_child(&p, &[deep]));
    }

    #[test]
    fn delete_keeps_content_edits_after_undo() {
        let mut p = project();
        let mut h = History::new(&p);
        let (a, b, a2) = (id(&p, "A"), id(&p, "B"), id(&p, "A2"));
        let out = h.delete(&mut p, &[a2, a, b], true);
        assert_eq!(titles(&p.root), "R");
        assert_eq!(out.status.as_deref(), Some("2 Einträge gelöscht"));
        h.undo(&mut p);
        assert_eq!(titles(&p.root), "R(A(A1,A2),B)");
        p.root.find_mut(a).unwrap().content = "neu".into();
        h.redo(&mut p);
        h.undo(&mut p);
        assert_eq!(p.root.find(a).unwrap().content, "neu");
    }

    #[test]
    fn select_after_delete_like_java() {
        let mut p = project();
        let mut h = History::new(&p);
        let (a1, a2) = (id(&p, "A1"), id(&p, "A2"));
        let out = h.delete(&mut p, &[a2], true);
        assert_eq!(out.selection, Some(vec![a1]));
        let out = h.delete(&mut p, &[a1], true);
        assert_eq!(out.selection, Some(vec![id(&p, "A")]));
    }

    #[test]
    fn promote_demote() {
        let mut p = project();
        let mut h = History::new(&p);
        let a2 = id(&p, "A2");
        h.promote(&mut p, &[a2]);
        assert_eq!(titles(&p.root), "R(A(A1),A2,B)");
        let b = id(&p, "B");
        h.demote(&mut p, &[b]);
        assert_eq!(titles(&p.root), "R(A(A1),A2(B))");
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(titles(&p.root), "R(A(A1,A2),B)");
        assert!(!History::can_promote(&p, &[id(&p, "A")]));
    }

    #[test]
    fn move_and_paste() {
        let mut p = project();
        let mut h = History::new(&p);
        let (a, b, a1) = (id(&p, "A"), id(&p, "B"), id(&p, "A1"));
        let out = h.move_nodes(&mut p, &[b], a, Some(0));
        assert_eq!(titles(&p.root), "R(A(B,A1,A2))");
        // zwischen Einträge: nichts aufklappen
        assert!(out.expand.is_empty());
        // auf einen Eintrag: diesen aufklappen
        let out = h.move_nodes(&mut p, &[b], a1, None);
        assert_eq!(titles(&p.root), "R(A(A1(B),A2))");
        assert_eq!(out.expand, vec![a1]);
        h.undo(&mut p);
        // nicht in den eigenen Teilbaum
        assert!(!h.move_nodes(&mut p, &[a], a1, None).changed);
        h.undo(&mut p);
        assert_eq!(titles(&p.root), "R(A(A1,A2),B)");
        let copy = p.root.find(a).unwrap().clone();
        let out = h.paste(&mut p, vec![copy], &[a1]);
        // passt nicht unter A1 (zu tief) → an die oberste Ebene
        assert_eq!(titles(&p.root), "R(A(A1,A2),B,A(A1,A2))");
        assert_ne!(out.selection.unwrap()[0], a);
    }
}
