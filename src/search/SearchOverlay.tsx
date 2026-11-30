import { useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import { ipc, type NodeId } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { flushPending } from "../lib/pending";
import { ancestors, useProject } from "../state/project";
import { useView } from "../state/view";
import { clearSearchMarks, editorView, showSearchMarks } from "../editor/editorBridge";
import { DoubleShift, indexAtOrAfter, indexBefore } from "./searchNav";

const WIDTH = 330;

/**
 * Schwebendes Suchfeld für den Inhalt aller Notizen (ersetzt `SearchOverlay`), geöffnet mit
 * zweimal Umschalt oder über das Menü. Gesucht wird erst mit Enter.
 */
export function SearchOverlay() {
  const open = useView((s) => s.searchOpen);
  const setOpen = useView((s) => s.setSearchOpen);
  const input = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const last = useRef<{ query: string; node: NodeId | null; start: number } | null>(null);
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState<{ text: string; error: boolean }>({ text: "", error: false });
  const [pos, setPos] = useState<{ left: number; top: number }>({ left: 0, top: 70 });

  // Zweimal Umschalt öffnet die Suche (nicht in Dialogen).
  useEffect(() => {
    const detector = new DoubleShift();
    const down = (e: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) return;
      if (detector.keyDown(e.key, e.timeStamp, e.repeat)) setOpen(true);
    };
    const up = (e: KeyboardEvent) => detector.keyUp(e.key, e.timeStamp);
    window.addEventListener("keydown", down, true);
    window.addEventListener("keyup", up, true);
    return () => {
      window.removeEventListener("keydown", down, true);
      window.removeEventListener("keyup", up, true);
    };
  }, [setOpen]);

  // Öffnen: Fokus merken, markierten Text übernehmen, am Cursor platzieren.
  useEffect(() => {
    if (!open) return;
    const active = document.activeElement as HTMLElement | null;
    if (active && !box.current?.contains(active)) returnFocus.current = active;

    const view = editorView();
    if (view) {
      const sel = view.state.sliceDoc(view.state.selection.main.from, view.state.selection.main.to);
      if (sel.trim() !== "" && !sel.includes("\n")) setQuery(sel.trim());
    }

    let place = { left: window.innerWidth - WIDTH - 24, top: 70 };
    if (view && view.hasFocus) {
      const r = view.coordsAtPos(view.state.selection.main.head);
      if (r) place = { left: r.left, top: r.bottom + 4 };
    }
    place.left = Math.max(4, Math.min(place.left, window.innerWidth - WIDTH - 4));
    place.top = Math.max(4, Math.min(place.top, window.innerHeight - 44));
    setPos(place);
    requestAnimationFrame(() => {
      input.current?.focus();
      input.current?.select();
    });
  }, [open]);

  const close = () => {
    setOpen(false);
    clearSearchMarks();
    last.current = null;
    setStatus({ text: "", error: false });
    const back = returnFocus.current;
    const fallback = editorView()?.contentDOM ?? document.querySelector<HTMLElement>("[data-outline-tree]");
    (back && back.isConnected ? back : fallback)?.focus();
  };

  // Esc schließt auch, wenn der Fokus woanders liegt.
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector("dialog[open]")) return;
      const inside = box.current?.contains(e.target as Node) ?? false;
      close();
      if (inside) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const step = async (direction: 1 | -1) => {
    if (query === "") {
      clearSearchMarks();
      setStatus({ text: "", error: false });
      last.current = null;
      return;
    }
    try {
      await flushPending();
      const result = await ipc.outlineSearch(query);
      if (result.hits.length === 0) {
        clearSearchMarks();
        last.current = { query, node: null, start: 0 };
        setStatus({ text: "Keine Treffer", error: true });
        return;
      }
      const prev = last.current;
      const fresh = !prev || prev.query !== query || prev.node === null;
      let index: number;
      if (fresh) {
        const node = useProject.getState().selection[0] ?? null;
        const view = editorView();
        const offset = view ? view.state.selection.main.head : 0;
        index = direction > 0 ? indexAtOrAfter(result, node, offset) : indexBefore(result, node, offset);
      } else {
        index = direction > 0
          ? indexAtOrAfter(result, prev.node, prev.start + 1)
          : indexBefore(result, prev.node, prev.start);
      }
      const hit = result.hits[index];
      last.current = { query, node: hit.node, start: hit.start };

      // Gliederung zeigen und den Eintrag wählen (lädt ihn ins Notizfeld).
      useView.getState().setArea("tree");
      const p = useProject.getState();
      if (p.snapshot) {
        const expanded = new Set(p.expanded);
        ancestors(p.snapshot.root, hit.node).forEach((a) => expanded.add(a));
        useProject.setState({ expanded });
      }
      p.select([hit.node]);
      showSearchMarks(
        hit.node,
        result.hits
          .filter((h) => h.node === hit.node)
          .map((h) => ({ from: h.start, to: h.start + h.length, current: h === hit })),
        hit.start,
      );
      setStatus({ text: `${index + 1} / ${result.hits.length}${result.truncated ? "+" : ""}`, error: false });
      requestAnimationFrame(() => {
        avoidHit(hit.start);
        input.current?.focus();
      });
    } catch (error) {
      reportError(error, "Suche fehlgeschlagen");
    }
  };

  /** Verdeckt das Feld den Treffer, rutscht es darunter (oder darüber). */
  const avoidHit = (start: number) => {
    const view = editorView();
    const el = box.current;
    if (!view || !el) return;
    const r = view.coordsAtPos(Math.min(start, view.state.doc.length));
    if (!r) return;
    const b = el.getBoundingClientRect();
    const hit = { top: r.top - 4, bottom: r.bottom + 4, left: r.left - 4, right: r.right + 4 };
    const intersects = b.left < hit.right && b.right > hit.left && b.top < hit.bottom && b.bottom > hit.top;
    if (!intersects) return;
    const below = hit.bottom + 2;
    const top = below + b.height <= window.innerHeight - 4 ? below : hit.top - b.height - 2;
    setPos((p) => ({ ...p, top: Math.max(4, top) }));
  };

  if (!open) return null;
  return (
    <div
      ref={box}
      role="search"
      style={{ left: pos.left, top: pos.top, width: WIDTH }}
      className="fixed z-40 flex items-center gap-1.5 rounded-lg border border-line-strong bg-surface px-2 py-1.5
        shadow-panel"
    >
      <input
        ref={input}
        aria-label="Suchen"
        title="Wort eingeben und Enter drücken"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            void step(e.shiftKey ? -1 : 1);
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            void step(-1);
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            void step(1);
          }
        }}
        className="h-6 min-w-0 flex-1 rounded border border-line-strong bg-surface px-1.5 text-[13px]
          outline-none focus:border-accent"
      />
      <button type="button" tabIndex={-1} title="Vorheriger Treffer (Shift+Enter)" aria-label="Vorheriger Treffer"
        onMouseDown={(e) => e.preventDefault()} onClick={() => void step(-1)}
        className="rounded p-1 text-muted hover:bg-hover hover:text-fg">
        <ChevronUp size={14} />
      </button>
      <button type="button" tabIndex={-1} title="Nächster Treffer (Enter)" aria-label="Nächster Treffer"
        onMouseDown={(e) => e.preventDefault()} onClick={() => void step(1)}
        className="rounded p-1 text-muted hover:bg-hover hover:text-fg">
        <ChevronDown size={14} />
      </button>
      <span className={`w-20 text-center text-[12px] ${status.error ? "text-danger" : "text-muted"}`}>
        {status.text}
      </span>
    </div>
  );
}
