import { create } from "zustand";
import type {
  Abilities, ColumnValue, NodeId, OutlineUpdate, RecentProject, Snapshot, TreeNode,
} from "../lib/ipc";

/** Zeilen in Anzeige-Reihenfolge (nur aufgeklappte Teilbäume), Wurzel unsichtbar wie in Java. */
export interface Row {
  node: TreeNode;
  depth: number;
  parent: NodeId;
  index: number;
}

export function visibleRows(root: TreeNode, expanded: ReadonlySet<NodeId>): Row[] {
  const rows: Row[] = [];
  const walk = (node: TreeNode, depth: number) => {
    node.children.forEach((child, index) => {
      rows.push({ node: child, depth, parent: node.id, index });
      if (expanded.has(child.id) && child.children.length > 0) walk(child, depth + 1);
    });
  };
  walk(root, 0);
  return rows;
}

export function findNode(root: TreeNode, id: NodeId): TreeNode | null {
  if (root.id === id) return root;
  for (const c of root.children) {
    const found = findNode(c, id);
    if (found) return found;
  }
  return null;
}

/** Pfad von der Wurzel bis `id` (ohne `id`). */
export function ancestors(root: TreeNode, id: NodeId): NodeId[] {
  const path: NodeId[] = [];
  const walk = (node: TreeNode): boolean => {
    if (node.id === id) return true;
    path.push(node.id);
    for (const c of node.children) if (walk(c)) return true;
    path.pop();
    return false;
  };
  return walk(root) ? path : [];
}

function subtreeIds(node: TreeNode, out: NodeId[] = []): NodeId[] {
  out.push(node.id);
  node.children.forEach((c) => subtreeIds(c, out));
  return out;
}

function allIds(root: TreeNode): Set<NodeId> {
  return new Set(subtreeIds(root));
}

function replaceContent(node: TreeNode, id: NodeId, content: string): TreeNode {
  if (node.id === id) return { ...node, content };
  let changed = false;
  const children = node.children.map((c) => {
    const n = replaceContent(c, id, content);
    if (n !== c) changed = true;
    return n;
  });
  return changed ? { ...node, children } : node;
}

function replaceValue(node: TreeNode, id: NodeId, col: number, value: ColumnValue): TreeNode {
  if (node.id === id) {
    const values = [...node.values];
    values[col] = value;
    return { ...node, values };
  }
  let changed = false;
  const children = node.children.map((c) => {
    const n = replaceValue(c, id, col, value);
    if (n !== c) changed = true;
    return n;
  });
  return changed ? { ...node, children } : node;
}

const NO_ABILITIES: Abilities = { promote: false, demote: false, addChild: true };

interface ProjectStore {
  snapshot: Snapshot | null;
  recent: RecentProject[];
  /**
   * Auswahl in der Reihenfolge von Javas `TreeSelectionModel`: der erste Eintrag ist der
   * „aktuelle“ (`getSelectedNode`, Notizfeld). Rust erwartet ihn als letzten, siehe
   * {@link coreSelection}.
   */
  selection: NodeId[];
  /** Anker für Umschalt-Klick. */
  anchor: NodeId | null;
  expanded: Set<NodeId>;
  /** Eintrag, dessen Titel gerade im Baum bearbeitet wird. */
  editing: NodeId | null;
  abilities: Abilities;

  setRecent: (recent: RecentProject[]) => void;
  /** Neues Projekt geladen: Auswahl und Aufklappzustand zurücksetzen. */
  load: (snapshot: Snapshot | null) => void;
  /** Gleiches Projekt, neuer Stand (z. B. Spalte umbenannt). */
  setSnapshot: (snapshot: Snapshot) => void;
  applyUpdate: (update: OutlineUpdate) => void;
  select: (ids: NodeId[], anchor?: NodeId | null) => void;
  setExpanded: (id: NodeId, open: boolean) => void;
  expandAll: () => void;
  collapseAll: () => void;
  setEditing: (id: NodeId | null) => void;
  setAbilities: (a: Abilities) => void;
  /** Lokale Kopie einer Notiz aktualisieren (Rust bekommt sie entprellt). */
  patchContent: (id: NodeId, content: string) => void;
  patchValue: (id: NodeId, column: number, value: ColumnValue) => void;
  markDirty: (dirty: boolean) => void;
}

export const useProject = create<ProjectStore>((set, get) => ({
  snapshot: null,
  recent: [],
  selection: [],
  anchor: null,
  expanded: new Set(),
  editing: null,
  abilities: NO_ABILITIES,

  setRecent: (recent) => set({ recent }),

  load: (snapshot) =>
    set({ snapshot, selection: [], anchor: null, expanded: new Set(), editing: null, abilities: NO_ABILITIES }),

  setSnapshot: (snapshot) => {
    const ids = allIds(snapshot.root);
    set((s) => ({
      snapshot,
      selection: s.selection.filter((id) => ids.has(id)),
      expanded: new Set([...s.expanded].filter((id) => ids.has(id))),
    }));
  },

  applyUpdate: ({ snapshot, outcome }) => {
    const ids = allIds(snapshot.root);
    const expanded = new Set([...get().expanded].filter((id) => ids.has(id)));
    // Aufklappen wie Java `expandSubtree`: der Knoten und alle Nachfahren, dazu seine Vorfahren.
    // Die Wurzel selbst ist unsichtbar und immer offen: ihren Teilbaum aufzuklappen hieße,
    // jeden Eintrag des Projekts aufzuklappen (z. B. nach Drop zwischen zwei obersten Einträgen).
    for (const id of outcome.expand) {
      if (id === snapshot.root.id) continue;
      const node = findNode(snapshot.root, id);
      if (!node) continue;
      ancestors(snapshot.root, id).forEach((a) => expanded.add(a));
      subtreeIds(node).forEach((n) => expanded.add(n));
    }
    let selection = get().selection.filter((id) => ids.has(id));
    if (outcome.selection) {
      selection = outcome.selection.filter((id) => ids.has(id));
      // Gewählte Einträge sichtbar machen.
      selection.forEach((id) => ancestors(snapshot.root, id).forEach((a) => expanded.add(a)));
    }
    set({
      snapshot,
      expanded,
      selection,
      anchor: selection[0] ?? null,
      editing: outcome.edit ?? null,
    });
  },

  select: (ids, anchor) =>
    set((s) => ({
      selection: ids,
      anchor: anchor === undefined ? (ids[0] ?? null) : anchor,
      editing: s.editing !== null && ids.includes(s.editing) ? s.editing : null,
    })),

  setExpanded: (id, open) =>
    set((s) => {
      const expanded = new Set(s.expanded);
      if (open) expanded.add(id);
      else expanded.delete(id);
      return { expanded };
    }),

  expandAll: () => {
    const snap = get().snapshot;
    if (snap) set({ expanded: allIds(snap.root) });
  },

  collapseAll: () => set({ expanded: new Set() }),

  setEditing: (editing) => set({ editing }),
  setAbilities: (abilities) => set({ abilities }),

  patchContent: (id, content) =>
    set((s) => (s.snapshot ? { snapshot: { ...s.snapshot, root: replaceContent(s.snapshot.root, id, content) } } : {})),

  patchValue: (id, column, value) =>
    set((s) => (s.snapshot ? { snapshot: { ...s.snapshot, root: replaceValue(s.snapshot.root, id, column, value) } } : {})),

  markDirty: (dirty) =>
    set((s) => (s.snapshot && s.snapshot.dirty !== dirty ? { snapshot: { ...s.snapshot, dirty } } : {})),
}));

/** Der „aktuelle“ Eintrag, wie `getSelectedNode` in Java. */
export function currentNode(): TreeNode | null {
  const { snapshot, selection } = useProject.getState();
  const id = selection[0];
  return snapshot && id !== undefined ? findNode(snapshot.root, id) : null;
}

/** Auswahl für die Rust-Befehle: der aktuelle Eintrag steht dort am Ende. */
export function coreSelection(): NodeId[] {
  return [...useProject.getState().selection].reverse();
}
