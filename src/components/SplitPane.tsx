import { useCallback, useRef, useState, type ReactNode } from "react";

export interface SplitPaneProps {
  /** Ausrichtung des Trenners: "horizontal" = links|rechts, "vertical" = oben/unten. */
  direction: "horizontal" | "vertical";
  first: ReactNode;
  second: ReactNode;
  /** Größe des zweiten Bereichs in px (horizontal) bzw. Anteil des ersten Bereichs (vertical, 0–1). */
  initial: number;
  minFirst?: number;
  minSecond?: number;
  showSecond?: boolean;
}

/** Verschiebbarer Trenner (ersetzt JSplitPane). */
export function SplitPane({ direction, first, second, initial, minFirst = 200, minSecond = 200,
                            showSecond = true }: SplitPaneProps) {
  const container = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState(initial);
  const horizontal = direction === "horizontal";

  const onPointerDown = useCallback((e: React.PointerEvent) => {
    e.preventDefault();
    const el = container.current;
    if (!el) return;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    const rect = el.getBoundingClientRect();
    const move = (ev: PointerEvent) => {
      if (horizontal) {
        const second = rect.right - ev.clientX;
        setSize(Math.max(minSecond, Math.min(rect.width - minFirst, second)));
      } else {
        const first = ev.clientY - rect.top;
        const clamped = Math.max(minFirst, Math.min(rect.height - minSecond, first));
        setSize(clamped / rect.height);
      }
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }, [horizontal, minFirst, minSecond]);

  const firstStyle = horizontal ? { flex: "1 1 0", minWidth: minFirst } : { flexBasis: `${size * 100}%` };
  const secondStyle = horizontal ? { width: size } : { flex: "1 1 0", minHeight: minSecond };

  return (
    <div ref={container} className={`flex min-h-0 min-w-0 flex-1 ${horizontal ? "flex-row" : "flex-col"}`}>
      <div className="flex min-h-0 min-w-0" style={showSecond ? firstStyle : { flex: "1 1 0" }}>{first}</div>
      {showSecond && (
        <>
          <div
            role="separator"
            aria-orientation={horizontal ? "vertical" : "horizontal"}
            onPointerDown={onPointerDown}
            className={`shrink-0 bg-line transition-colors hover:bg-accent
              ${horizontal ? "w-px cursor-col-resize px-[2px] bg-clip-content" : "h-px cursor-row-resize py-[2px] bg-clip-content"}`}
          />
          <div className="flex min-h-0 min-w-0" style={secondStyle}>{second}</div>
        </>
      )}
    </div>
  );
}
