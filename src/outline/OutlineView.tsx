import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { AlertTriangle, ChevronDown, ChevronRight, FileText, X } from "lucide-react";
import type { Column, ColumnValue, NodeId, TreeNode } from "../lib/ipc";
import { ipc } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { debounced, registerFlush } from "../lib/pending";
import { isMac } from "../lib/platform";
import { useProject, visibleRows, type Row } from "../state/project";
import { useSettings } from "../state/settings";
import * as A from "../app/actions";
import {
  clickSelection, dropAllowed, dropPosition, dropTarget, stepSelection, type DropPosition, type DropTarget,
} from "./selection";
import { clearDragCursor, setDragCursor } from "./dragCursor";

const ROW_H = 24;
const INDENT = 18;

/** Breite einer Spalte wie in Java: Checkbox nach Titel, Textfeld etwa 40 Zeichen. */
function columnWidth(c: Column): string {
  return c.type === "CHECKBOX" ? `calc(${Math.max(c.title.length, 2)}ch + 40px)` : "calc(40ch + 12px)";
}

/** Gliederung mit Spalten (ersetzt `OutlinePanel`, `HeaderPanel`, `ColumnPanel`). */
export function OutlineView() {
  const snapshot = useProject((s) => s.snapshot)!;
  const expanded = useProject((s) => s.expanded);
  const selection = useProject((s) => s.selection);
  const editing = useProject((s) => s.editing);
  const showIcon = useSettings((s) => s.settings.showIcon);
  const rows = useMemo(() => visibleRows(snapshot.root, expanded), [snapshot.root, expanded]);
  const rowIds = useMemo(() => rows.map((r) => r.node.id), [rows]);
  const treeRef = useRef<HTMLDivElement>(null);
  const areaRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<DragState | null>(null);

  // Auswahl geändert → Fähigkeiten (Aus-/Einrücken) neu bestimmen, Zeile sichtbar machen.
  useEffect(() => {
    void A.refreshAbilities();
    const id = selection[0];
    if (id !== undefined) {
      treeRef.current?.querySelector(`[data-row="${id}"]`)?.scrollIntoView({ block: "nearest" });
    }
  }, [selection]);

  // Neuer Eintrag: Titel sofort bearbeiten (Java `startEditing`), danach Fokus zurück.
  useEffect(() => {
    if (editing === null) treeRef.current?.focus({ preventScroll: true });
  }, [editing]);

  const select = (ids: NodeId[], anchor?: NodeId | null) => useProject.getState().select(ids, anchor);

  const onRowPointerDown = (e: PointerEvent, row: Row) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("input, button, [data-cell]")) return;
    const p = useProject.getState();
    const mods = { toggle: isMac() ? e.metaKey : e.ctrlKey, range: e.shiftKey };
    const alreadySelected = p.selection.includes(row.node.id);
    if (!(alreadySelected && !mods.toggle && !mods.range)) {
      const next = clickSelection(rowIds, p.selection, p.anchor, row.node.id, mods);
      select(next.selection, next.anchor);
    }
    treeRef.current?.focus({ preventScroll: true });
    startDrag(e, alreadySelected ? p.selection : [row.node.id], row.node.id, mods);
  };

  /** Klick auf die leere Fläche unter oder neben den Einträgen hebt die Auswahl auf. */
  const onBackgroundPointerDown = (e: PointerEvent) => {
    if (e.button !== 0 || editing !== null) return;
    if ((e.target as HTMLElement).closest("[data-row], [data-outline-header], input, button")) return;
    if (useProject.getState().selection.length > 0) select([], null);
    treeRef.current?.focus({ preventScroll: true });
  };

  /** Ziehen mit Zeigerereignissen (HTML5-Drag & Drop kollidiert unter Windows mit dem Datei-Drop). */
  const startDrag = (e: PointerEvent, ids: NodeId[], clicked: NodeId,
                     mods: { toggle: boolean; range: boolean }) => {
    const startY = e.clientY;
    const startX = e.clientX;
    const parents = new Map(rows.map((r) => [r.node.id, r.parent]));
    let active = false;
    let state: DragState = { ids, over: null, pos: "on", target: null };
    const move = (ev: globalThis.PointerEvent) => {
      if (!active && Math.hypot(ev.clientX - startX, ev.clientY - startY) < 5) return;
      active = true;
      const el = document.elementFromPoint(ev.clientX, ev.clientY)?.closest<HTMLElement>("[data-row]");
      const row = el ? rows.find((r) => r.node.id === Number(el.dataset.row)) : undefined;
      const last = rows.at(-1);
      if (el && row && dropAllowed(parents, ids, row.node.id)) {
        const rect = el.getBoundingClientRect();
        const pos = dropPosition(ev.clientY - rect.top, rect.height);
        state = { ids, over: row.node.id, pos, target: dropTarget(row, pos, expanded.has(row.node.id)) };
      } else if (!el && last && belowRows(ev, last.node.id)) {
        // Freie Fläche unter dem letzten Eintrag: als letzten Eintrag der obersten Ebene anhängen.
        const target = { parent: snapshot.root.id, index: snapshot.root.children.length, depth: 0 };
        state = { ids, over: last.node.id, pos: "after", target };
      } else {
        state = { ids, over: null, pos: "on", target: null };
      }
      setDragCursor(state.target !== null);
      setDrag(state);
    };
    const finish = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", escape, true);
      clearDragCursor();
      setDrag(null);
    };
    const up = () => {
      finish();
      if (!active) {
        // Klick auf bereits gewählten Eintrag ohne Ziehen: nur diesen wählen.
        if (!mods.toggle && !mods.range) select([clicked], clicked);
        return;
      }
      if (!state.target) return;
      const ordered = rowIds.filter((id) => ids.includes(id));
      void A.moveEntries(ordered, state.target.parent, state.target.index);
    };
    const cancel = () => finish();
    /** Esc bricht das Ziehen ab, ohne etwas zu verschieben. */
    const escape = (ev: globalThis.KeyboardEvent) => {
      if (ev.key !== "Escape" || !active) return;
      ev.preventDefault();
      ev.stopPropagation();
      finish();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", escape, true);
  };

  /** Zeiger in der Gliederung, aber unterhalb der letzten Zeile? */
  const belowRows = (ev: globalThis.PointerEvent, lastId: NodeId) => {
    const area = areaRef.current?.getBoundingClientRect();
    const last = treeRef.current?.querySelector(`[data-row="${lastId}"]`)?.getBoundingClientRect();
    if (!area || !last) return false;
    return ev.clientX >= area.left && ev.clientX <= area.right && ev.clientY >= last.bottom
      && ev.clientY <= area.bottom;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (editing !== null) return;
    const p = useProject.getState();
    const mod = isMac() ? e.metaKey : e.ctrlKey;
    const current = p.selection[0];
    const currentRow = rows.find((r) => r.node.id === current);
    const handled = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    switch (e.key) {
      case "ArrowUp":
      case "ArrowDown": {
        if (mod) return;
        const step = stepSelection(rowIds, p.selection, p.anchor, e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
        if (step) select(step.selection, step.anchor);
        handled();
        return;
      }
      case "ArrowLeft":
        handled();
        if (mod) return void A.promote();
        if (!currentRow) return;
        if (p.expanded.has(currentRow.node.id) && currentRow.node.children.length > 0) {
          p.setExpanded(currentRow.node.id, false);
        } else if (currentRow.parent !== snapshot.root.id) {
          select([currentRow.parent]);
        }
        return;
      case "ArrowRight":
        handled();
        if (mod) return void A.demote();
        if (!currentRow || currentRow.node.children.length === 0) return;
        if (!p.expanded.has(currentRow.node.id)) p.setExpanded(currentRow.node.id, true);
        else select([currentRow.node.children[0].id]);
        return;
      case "Home":
      case "End":
        if (rowIds.length) select([e.key === "Home" ? rowIds[0] : rowIds.at(-1)!]);
        handled();
        return;
      case "Enter":
        handled();
        if (mod && e.shiftKey) return A.toggleAll();
        if (mod) return A.renameCurrent();
        if (!e.shiftKey && !e.altKey) A.toggleCurrent();
        return;
      case "F2":
        handled();
        A.renameCurrent();
        return;
      case "Delete":
      case "Backspace":
        handled();
        void A.deleteEntries();
        return;
    }
  };

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div ref={areaRef} data-outline-area className="min-h-0 flex-1 overflow-auto" onPointerDown={onBackgroundPointerDown}>
        <div className="min-w-max">
          <Header title={snapshot.title} columns={snapshot.columns} />
          <div
            ref={treeRef}
            data-outline-tree
            role="tree"
            aria-label="Gliederung"
            aria-multiselectable
            tabIndex={0}
            onKeyDown={onKeyDown}
            onCopy={(e) => {
              if (editing !== null) return;
              e.preventDefault();
              void A.copyEntries();
            }}
            onCut={(e) => {
              if (editing !== null) return;
              e.preventDefault();
              void A.cutEntries();
            }}
            onPaste={(e) => {
              if (editing !== null) return;
              e.preventDefault();
              void A.pasteEntries();
            }}
            className="pb-8 outline-none"
          >
            {rows.length === 0 && (
              <p className="px-4 py-6 text-[12.5px] text-muted">
                Noch keine Einträge. Lege mit „Eintrag“ in der Werkzeugleiste den ersten an.
              </p>
            )}
            {rows.map((row) => (
              <OutlineRow
                key={row.node.id}
                row={row}
                columns={snapshot.columns}
                selected={selection.includes(row.node.id)}
                current={selection[0] === row.node.id}
                expanded={expanded.has(row.node.id)}
                editing={editing === row.node.id}
                showIcon={showIcon}
                drop={drag?.target && drag.over === row.node.id ? { pos: drag.pos, depth: drag.target.depth } : null}
                onPointerDown={(e) => onRowPointerDown(e, row)}
              />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

/** Kopfzeile: Titel des Dokuments (ADR-005) und Spaltenköpfe (Java `ColumnHeader`). */
function Header({ title, columns }: { title: string; columns: Column[] }) {
  return (
    <div data-outline-header className="sticky top-0 z-10 flex h-7 border-b border-line bg-surface-2 text-[12px] font-semibold">
      <div className="flex min-w-[240px] flex-1 items-center">
        <EditableTitle value={title} label="Titel des Dokuments" onCommit={(t) => void A.setDocumentTitle(t)}
          className="px-3" />
      </div>
      {columns.map((c) => (
        <ColumnHeader key={c.id} column={c} />
      ))}
    </div>
  );
}

function ColumnHeader({ column }: { column: Column }) {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [editKey, setEditKey] = useState(0);
  return (
    <div
      className="group relative flex shrink-0 items-center border-l border-line hover:bg-hover"
      style={{ width: columnWidth(column) }}
      onContextMenu={(e) => {
        e.preventDefault();
        setMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      <EditableTitle key={editKey} value={column.title} label={`Spalte ${column.title}`} maxLength={20}
        onCommit={(t) => void A.renameColumn(column.id, t)} className="px-2" />
      <button
        type="button"
        aria-label="Spalte entfernen"
        title="Spalte entfernen"
        onClick={() => void A.removeColumn(column.id)}
        className="mr-1 hidden rounded p-0.5 text-danger/70 hover:bg-danger/10 hover:text-danger group-hover:block"
      >
        <X size={13} />
      </button>
      {menu && (
        <ContextMenu x={menu.x} y={menu.y} onClose={() => setMenu(null)} items={[
          { label: "Umbenennen", run: () => setEditKey((k) => k + 1) },
          { label: "Spalte entfernen", danger: true, run: () => void A.removeColumn(column.id) },
        ]} />
      )}
    </div>
  );
}

/** Text, der per Klick zum Eingabefeld wird (Enter/Fokusverlust übernimmt, Esc bricht ab). */
function EditableTitle({ value, label, onCommit, className = "", maxLength }: {
  value: string; label: string; onCommit: (v: string) => void; className?: string; maxLength?: number;
}) {
  const [edit, setEdit] = useState<string | null>(null);
  const done = useRef(false);
  if (edit === null) {
    return (
      <button type="button" title={`${label} – zum Ändern klicken`} onClick={() => {
        done.current = false;
        setEdit(value);
      }}
        className={`h-full min-w-0 flex-1 truncate text-left ${className}`}>
        {value || <span className="font-normal text-faint">(ohne Titel)</span>}
      </button>
    );
  }
  const commit = () => {
    if (done.current) return;
    done.current = true;
    if (edit !== value) onCommit(edit);
    setEdit(null);
  };
  return (
    <input
      autoFocus
      aria-label={label}
      value={edit}
      maxLength={maxLength}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setEdit(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") commit();
        if (e.key === "Escape") {
          done.current = true;
          setEdit(null);
        }
      }}
      className={`h-full min-w-0 flex-1 bg-surface font-normal outline-none ring-1 ring-accent ${className}`}
    />
  );
}

interface DragState {
  ids: NodeId[];
  /** Zeile unter dem Zeiger, `null` = keine gültige Ablagestelle. */
  over: NodeId | null;
  pos: DropPosition;
  target: DropTarget | null;
}

interface RowProps {
  row: Row;
  columns: Column[];
  selected: boolean;
  current: boolean;
  expanded: boolean;
  editing: boolean;
  showIcon: boolean;
  /** Ablage über dieser Zeile: Rahmen („hinein“) oder Einfügelinie in Ebene `depth`. */
  drop: { pos: DropPosition; depth: number } | null;
  onPointerDown: (e: PointerEvent) => void;
}

function OutlineRow({ row, columns, selected, current, expanded, editing, showIcon, drop, onPointerDown }: RowProps) {
  const { node, depth } = row;
  const hasChildren = node.children.length > 0;
  const hasContent = node.content.trim().length > 0;
  return (
    <div
      data-row={node.id}
      role="treeitem"
      aria-selected={selected}
      aria-expanded={hasChildren ? expanded : undefined}
      aria-level={depth + 1}
      onPointerDown={onPointerDown}
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest("[data-cell], button")) return;
        useProject.getState().setEditing(node.id);
      }}
      className={`group relative flex text-[13px]
        ${selected ? "bg-accent text-white" : "hover:bg-hover"}
        ${drop?.pos === "on" ? "ring-2 ring-inset ring-accent" : ""}`}
      style={{ height: ROW_H }}
    >
      {drop && drop.pos !== "on" && <InsertLine edge={drop.pos === "before" ? "top" : "bottom"} depth={drop.depth} />}
      <div className="flex min-w-[240px] flex-1 items-center gap-1 pr-2" style={{ paddingLeft: 6 + depth * INDENT }}>
        <button
          type="button"
          tabIndex={-1}
          aria-label={expanded ? "Zuklappen" : "Aufklappen"}
          onClick={() => useProject.getState().setExpanded(node.id, !expanded)}
          className={`flex h-4 w-4 shrink-0 items-center justify-center rounded ${hasChildren ? "" : "invisible"}
            ${selected ? "text-white/90" : "text-muted"}`}
        >
          {expanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
        </button>
        <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${selected ? "bg-white/80" : "bg-faint"}`} />
        {editing ? (
          <TitleEditor id={node.id} value={node.title} />
        ) : (
          <span className={`min-w-0 truncate ${current ? "font-medium" : ""}`}>{node.title}</span>
        )}
        {node.titleWarning && !editing && (
          <span title={"Der Titel enthält Zeichen, die LaTeX als Befehl liest (& % $ # _ { } ~ ^).\n"
            + "Schreibe sie mit Backslash, z. B. \\& oder \\%."}
            className={selected ? "text-white" : "text-amber-600 dark:text-amber-400"}>
            <AlertTriangle size={12} />
          </span>
        )}
        {showIcon && hasContent && !editing && (
          <FileText size={12} className={`ml-auto shrink-0 ${selected ? "text-white/80" : "text-faint"}`}
            aria-label="Enthält Text" />
        )}
      </div>
      {columns.map((c, i) => (
        <Cell key={c.id} column={c} node={node} value={node.values[i]} index={i} selected={selected} />
      ))}
    </div>
  );
}

/**
 * Einfügelinie zwischen zwei Zeilen: liegt mittig auf der Zeilengrenze, beginnt in der
 * Einrückung der Zielebene und hat einen Kreis am Anfang. Der helle Rand hält sie auch auf
 * gewählten (blauen) Zeilen sichtbar.
 */
function InsertLine({ edge, depth }: { edge: "top" | "bottom"; depth: number }) {
  return (
    <div
      data-insert-line={edge}
      aria-hidden
      className="pointer-events-none absolute right-0 z-[5] flex items-center"
      style={{ left: 18 + depth * INDENT, height: 8, [edge]: -4 }}
    >
      <span className="h-2 w-2 shrink-0 rounded-full border-2 border-accent bg-surface" />
      <span className="h-[3px] flex-1 rounded-full bg-accent ring-1 ring-surface" />
    </div>
  );
}

function TitleEditor({ id, value }: { id: NodeId; value: string }) {
  const [text, setText] = useState(value);
  const done = useRef(false);
  const finish = (commit: boolean) => {
    if (done.current) return;
    done.current = true;
    if (commit && text !== value) void A.setTitle(id, text);
    useProject.getState().setEditing(null);
  };
  return (
    <input
      autoFocus
      aria-label="Titel des Eintrags"
      value={text}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => finish(true)}
      onPointerDown={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") finish(true);
        if (e.key === "Escape") finish(false);
      }}
      className="h-[20px] min-w-0 flex-1 rounded-sm bg-surface px-1 text-fg outline-none ring-1 ring-accent"
    />
  );
}

function Cell({ column, node, value, index, selected }: {
  column: Column; node: TreeNode; value: ColumnValue; index: number; selected: boolean;
}) {
  const send = useMemo(() => debounced<ColumnValue>(async (v) => {
    try {
      const dirty = await ipc.columnSetValue(column.id, node.id, v);
      useProject.getState().markDirty(dirty);
    } catch (error) {
      reportError(error, "Wert konnte nicht gespeichert werden");
    }
  }, 300), [column.id, node.id]);
  useEffect(() => registerFlush(send.flush), [send]);
  useEffect(() => () => void send.flush(), [send]);

  const set = (v: ColumnValue, immediate = false) => {
    useProject.getState().patchValue(node.id, index, v);
    send.push(v);
    if (immediate) void send.flush();
  };
  return (
    <div data-cell className={`flex shrink-0 items-center justify-center border-l
      ${selected ? "border-white/25" : "border-line"}`} style={{ width: columnWidth(column) }}>
      {column.type === "CHECKBOX" ? (
        <input type="checkbox" aria-label={`${column.title}: ${node.title}`} checked={value === true}
          onChange={(e) => set(e.target.checked, true)} className="h-3.5 w-3.5 accent-accent" />
      ) : (
        <input type="text" aria-label={`${column.title}: ${node.title}`} value={String(value ?? "")}
          onChange={(e) => set(e.target.value)} onKeyDown={(e) => e.stopPropagation()}
          className={`h-full w-full bg-transparent px-1.5 text-[12px] outline-none focus:bg-surface focus:text-fg
            ${selected ? "text-white placeholder:text-white/60" : ""}`} />
      )}
    </div>
  );
}

export function ContextMenu({ x, y, items, onClose }: {
  x: number; y: number; onClose: () => void;
  items: { label: string; run: () => void; danger?: boolean }[];
}) {
  useEffect(() => {
    const close = () => onClose();
    window.addEventListener("pointerdown", close);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("blur", close);
    };
  }, [onClose]);
  return (
    <div role="menu" className="fixed z-50 min-w-[160px] rounded-lg border border-line bg-surface py-1 text-[12.5px]
      font-normal shadow-panel" style={{ left: x, top: y }} onPointerDown={(e) => e.stopPropagation()}>
      {items.map((it) => (
        <button key={it.label} role="menuitem" type="button" onClick={() => {
          onClose();
          it.run();
        }}
          className={`block w-full px-3 py-1 text-left hover:bg-hover ${it.danger ? "text-danger" : ""}`}>
          {it.label}
        </button>
      ))}
    </div>
  );
}
