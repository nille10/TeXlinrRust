import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";

export interface MenuItem {
  label: string;
  run: () => void;
  danger?: boolean;
  disabled?: boolean;
  /** Angezeigtes Kürzel, z. B. „Strg+C“. */
  shortcut?: string;
}

/** `"-"` = Trennlinie. */
export type MenuEntry = MenuItem | "-";

/**
 * Kleines Kontextmenü an der Zeigerposition. Schließt bei Klick daneben, Esc, Scrollen und
 * Fensterwechsel; Pfeiltasten wählen, Enter führt aus. Bleibt im sichtbaren Fensterbereich.
 */
export function ContextMenu({ x, y, items, onClose, label }: {
  x: number; y: number; items: MenuEntry[]; onClose: () => void; label?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const left = Math.max(4, Math.min(x, window.innerWidth - r.width - 4));
    const top = y + r.height > window.innerHeight - 4 ? Math.max(4, y - r.height) : y;
    setPos({ left, top });
    // Fokus aufs Menü selbst (ohne sichtbaren Rahmen); Pfeiltasten wählen dann den ersten Eintrag.
    el.focus({ preventScroll: true });
  }, [x, y]);

  useEffect(() => {
    const close = () => onClose();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", key, true);
    };
  }, [onClose]);

  /** Pfeiltasten bewegen den Fokus über die aktiven Einträge. */
  const onKeyDown = (e: ReactKeyboardEvent) => {
    e.stopPropagation();
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
    e.preventDefault();
    const buttons = [...(ref.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    if (buttons.length === 0) return;
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = e.key === "Home" ? 0 : e.key === "End" ? buttons.length - 1
      : (i + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length;
    buttons[next].focus();
  };

  return (
    <div ref={ref} role="menu" aria-label={label} tabIndex={-1} onKeyDown={onKeyDown}
      className="fixed outline-none z-50 min-w-[180px] rounded-lg border border-line bg-surface py-1 text-[12.5px]
        font-normal text-fg shadow-panel"
      style={pos} onPointerDown={(e) => e.stopPropagation()} onContextMenu={(e) => e.preventDefault()}>
      {items.map((it, i) => it === "-" ? (
        <div key={`sep-${i}`} role="separator" className="my-1 h-px bg-line" />
      ) : (
        <button key={it.label} role="menuitem" type="button" disabled={it.disabled} onClick={() => {
          onClose();
          it.run();
        }}
          className={`flex w-full items-center gap-4 px-3 py-1 text-left outline-none
            enabled:hover:bg-hover enabled:focus:bg-hover disabled:opacity-40
            ${it.danger ? "text-danger" : ""}`}>
          <span className="flex-1">{it.label}</span>
          {it.shortcut && <span className="text-[11px] text-muted">{it.shortcut}</span>}
        </button>
      ))}
    </div>
  );
}
