import { Fragment, useEffect, useRef, type ReactNode } from "react";
import {
  acceptCompletion, autocompletion, closeCompletion, completionKeymap, startCompletion,
  type Completion, type CompletionContext as CmContext, type CompletionResult,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { Annotation, Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap, placeholder } from "@codemirror/view";
import { Bold, CornerDownLeft, Italic, Pilcrow, Underline } from "lucide-react";
import { ipc, type NodeId } from "../lib/ipc";
import { debounced, registerFlush } from "../lib/pending";
import { reportError } from "../lib/errors";
import { findNode, useProject } from "../state/project";
import { editorLoaded, registerEditor, selectionWatcher } from "./editorBridge";
import { searchMarks, setSearchMarks } from "./searchMarks";
import { candidates, findContext, MAX_ROWS } from "./completion";
import { formatChange, type FormatId } from "./formatting";

const FORMAT_BUTTONS: { id: FormatId; label: string; icon: ReactNode }[] = [
  { id: "bold", label: "Fett (\\textbf{})", icon: <Bold size={14} /> },
  { id: "italic", label: "Kursiv (\\textit{})", icon: <Italic size={14} /> },
  { id: "underline", label: "Unterstrichen (\\underline{})", icon: <Underline size={14} /> },
  { id: "quotes", label: "Anführungszeichen (\\glqq … \\grqq{})",
    icon: <span className="text-[14px] leading-none font-semibold">„“</span> },
  { id: "newline", label: "Neue Zeile (\\\\)", icon: <CornerDownLeft size={14} /> },
  { id: "paragraph", label: "Neuer Absatz (Leerzeile)", icon: <Pilcrow size={14} /> },
];

/** Kennzeichnet Änderungen, die nicht vom Tippen kommen (Laden eines Eintrags). */
const external = Annotation.define<boolean>();

// ── Vervollständigung ────────────────────────────────────────────────────────

async function completionSource(cm: CmContext): Promise<CompletionResult | null> {
  const line = cm.state.doc.lineAt(cm.pos);
  const ctx = findContext(cm.state.sliceDoc(line.from, cm.pos), line.from);
  if (!ctx) return null;
  // Die Liste kommt bei jedem Öffnen frisch aus dem Projekt (neue Bilder und Quellen sofort).
  let items;
  try {
    items = await ipc.completionItems();
  } catch {
    return null;
  }
  const list = candidates(ctx, items.figures, items.citations);
  if (!list) return null;
  const options: Completion[] = list.map((item, i) => ({
    label: item.insert,
    detail: item.detail,
    boost: -i,
    apply: (view, _c, from, to) => {
      view.dispatch({
        changes: { from, to, insert: item.insert },
        selection: { anchor: from + item.insert.length },
        userEvent: "input.complete",
      });
      // Nach einem Kürzel gleich die passende Liste (Schlüssel, Labels) öffnen.
      if (ctx.kind === "shortcut") setTimeout(() => startCompletion(view), 0);
    },
  }));
  return { from: ctx.start, to: cm.pos, options, filter: false };
}

/** Öffnet die Auswahl auch beim Löschen, wie Java bei jeder Dokumentänderung. */
const reopenOnDelete = EditorView.updateListener.of((u) => {
  if (!u.docChanged || !u.transactions.some((t) => t.isUserEvent("delete"))) return;
  const pos = u.state.selection.main.head;
  const line = u.state.doc.lineAt(pos);
  if (findContext(u.state.sliceDoc(line.from, pos), line.from)) startCompletion(u.view);
  else closeCompletion(u.view);
});

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "13px", backgroundColor: "transparent", color: "var(--text)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--font-sans)", lineHeight: "1.5", overflow: "auto" },
  ".cm-content": { padding: "8px", caretColor: "var(--text)" },
  ".cm-line": { padding: "0" },
  ".cm-placeholder": { color: "var(--text-faint)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "color-mix(in srgb, var(--accent) 28%, transparent) !important",
  },
  ".cm-hit": { backgroundColor: "color-mix(in srgb, var(--accent) 27%, transparent)" },
  ".cm-hit-current": { backgroundColor: "var(--accent)", color: "white" },
  ".cm-tooltip.cm-tooltip-autocomplete": {
    border: "1px solid var(--border-strong)", backgroundColor: "var(--surface)", borderRadius: "6px",
    boxShadow: "var(--shadow)", overflow: "hidden",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": {
    fontFamily: "var(--font-sans)", minWidth: "240px", maxWidth: "620px", maxHeight: `${MAX_ROWS * 26}px`,
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "4px 8px", lineHeight: "18px" },
  ".cm-completionLabel": { fontWeight: "600" },
  ".cm-completionDetail": { marginLeft: "14px", fontStyle: "normal", color: "var(--text-muted)" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": { backgroundColor: "var(--accent)", color: "white" },
  ".cm-tooltip-autocomplete ul li[aria-selected] .cm-completionDetail": { color: "white" },
});

function extensions(editable: Compartment): Extension[] {
  return [
    // Nur "\n" trennt Zeilen; "\r" bleibt erhalten (der Inhalt geht unverändert an Rust).
    EditorState.lineSeparator.of("\n"),
    history(),
    EditorView.lineWrapping,
    editable.of([EditorView.editable.of(false), EditorState.readOnly.of(true)]),
    placeholder(""),
    autocompletion({
      override: [completionSource],
      activateOnTyping: true,
      icons: false,
      maxRenderedOptions: 100,
      defaultKeymap: true,
      closeOnBlur: true,
    }),
    reopenOnDelete,
    searchMarks,
    keymap.of([
      { key: "Tab", run: acceptCompletion },
      { key: "Ctrl-Space", run: startCompletion },
      ...completionKeymap,
      ...historyKeymap,
      ...defaultKeymap,
    ]),
    theme,
  ];
}

/** Notizbereich für den aktuellen Eintrag (ersetzt `TextWindow` und `TextCompletion`). */
export function NoteEditor() {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const loadedId = useRef<NodeId | null>(null);
  const editable = useRef(new Compartment());
  const current = useProject((s) => {
    const id = s.selection[0];
    return s.snapshot && id !== undefined ? findNode(s.snapshot.root, id) : null;
  });

  const sender = useRef(debounced<{ id: NodeId; content: string }>(async ({ id, content }) => {
    try {
      const dirty = await ipc.nodeSetContent(id, content);
      useProject.getState().markDirty(dirty);
    } catch (error) {
      reportError(error, "Notiz konnte nicht gespeichert werden");
    }
  }));

  useEffect(() => {
    const view = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: "",
        extensions: [
          ...extensions(editable.current),
          selectionWatcher,
          EditorView.updateListener.of((u) => {
            const id = loadedId.current;
            if (!u.docChanged || id === null || u.transactions.every((t) => t.annotation(external))) return;
            const content = u.state.doc.toString();
            useProject.getState().patchContent(id, content);
            sender.current.push({ id, content });
          }),
        ],
      }),
    });
    viewRef.current = view;
    registerEditor(view);
    const unregister = registerFlush(() => sender.current.flush());
    return () => {
      void sender.current.flush();
      unregister();
      registerEditor(null);
      view.destroy();
      viewRef.current = null;
      // Ein neuer Editor (z. B. doppelte Effekte im Entwicklungsmodus) lädt den Eintrag neu.
      loadedId.current = null;
    };
  }, []);

  // Anderer Eintrag gewählt → neu laden (Cursor an den Anfang, wie `loadNode`).
  // Gleicher Eintrag, aber Inhalt von außen geändert (z. B. Rückgängig) → übernehmen.
  const currentId = current?.id ?? null;
  const currentContent = current?.content ?? "";
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (loadedId.current !== currentId) {
      void sender.current.flush();
      loadedId.current = currentId;
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: currentContent },
        selection: { anchor: 0 },
        effects: [
          setSearchMarks.of([]),
          editable.current.reconfigure(currentId === null
            ? [EditorView.editable.of(false), EditorState.readOnly.of(true)]
            : []),
        ],
        annotations: [external.of(true)],
        scrollIntoView: true,
      });
      editorLoaded(currentId);
      return;
    }
    if (view.state.doc.toString() !== currentContent) {
      const head = Math.min(view.state.selection.main.head, currentContent.length);
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: currentContent },
        selection: { anchor: head },
        annotations: [external.of(true)],
      });
    }
  }, [currentId, currentContent]);

  const format = (id: FormatId) => {
    const view = viewRef.current;
    if (!view || loadedId.current === null) return;
    view.dispatch(formatChange(view.state, id));
    view.focus();
  };

  return (
    <section aria-label="Notiz" className="flex min-h-0 min-w-0 flex-1 flex-col bg-surface px-2 pt-1.5 pb-2">
      <div className="flex items-center gap-2 pb-1">
        <div data-note-title className="min-w-0 flex-1 truncate px-1 text-[12px] font-semibold">
          {current ? current.title : "Kein Element ausgewählt"}
        </div>
        <div role="toolbar" aria-label="Formatierung" className="flex shrink-0 items-center gap-0.5">
          {FORMAT_BUTTONS.map((b) => (
            <Fragment key={b.id}>
              {b.id === "newline" && <span aria-hidden className="mx-1 h-4 w-px bg-line" />}
              <button
                type="button"
                aria-label={b.label}
                title={b.label}
                disabled={!current}
                // Fokus und Auswahl bleiben im Editor.
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => format(b.id)}
                className="inline-flex h-6 w-6 items-center justify-center rounded text-muted transition-colors
                  duration-150 hover:bg-hover hover:text-fg disabled:cursor-not-allowed disabled:opacity-35
                  disabled:hover:bg-transparent"
              >
                {b.icon}
              </button>
            </Fragment>
          ))}
        </div>
      </div>
      <div
        ref={host}
        data-note-editor
        className={`min-h-0 flex-1 overflow-hidden rounded-md ring-1 ring-line
          ${current ? "bg-surface" : "bg-surface-2 opacity-60"}`}
      />
    </section>
  );
}
