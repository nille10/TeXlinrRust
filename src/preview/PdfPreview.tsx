import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { inTauri, ipc } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { loadPdf, type PDFDocumentProxy } from "../lib/pdf";
import { isMac } from "../lib/platform";
import { useBuild } from "../state/build";
import { useProject } from "../state/project";
import { useSettings } from "../state/settings";
import { jumpToSource } from "../app/actions";
import {
  A4, anchoredScroll, clampZoom, fitZoom, INITIAL_ZOOM, layout, nextPreset, renderScale, wheelZoom, zoomLabel,
  type Layout, type PageRect,
} from "./zoom";

interface Pdf {
  doc: PDFDocumentProxy;
  w: number[];
  h: number[];
  generation: number;
}

/** Eine Seite: weißes Blatt, darauf das gerenderte Bild, sobald sie sichtbar ist. */
function Page({ pdf, index, rect, scale, visible }: {
  pdf: Pdf | null; index: number; rect: PageRect; scale: number; visible: boolean;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const rendered = useRef<{ generation: number; scale: number } | null>(null);

  useEffect(() => {
    if (!pdf || !visible) return;
    const r = rendered.current;
    if (r && r.generation === pdf.generation && r.scale === scale) return;
    let cancelled = false;
    let task: { cancel: () => void } | null = null;
    void (async () => {
      try {
        const page = await pdf.doc.getPage(index + 1);
        if (cancelled) return;
        const viewport = page.getViewport({ scale: scale * (96 / 72) });
        // Erst offscreen zeichnen, damit das alte Bild bis dahin stehen bleibt.
        const off = document.createElement("canvas");
        off.width = Math.ceil(viewport.width);
        off.height = Math.ceil(viewport.height);
        const ctx = off.getContext("2d")!;
        const t = page.render({ canvasContext: ctx, viewport });
        task = t;
        await t.promise;
        if (cancelled || !canvas.current) return;
        canvas.current.width = off.width;
        canvas.current.height = off.height;
        canvas.current.getContext("2d")!.drawImage(off, 0, 0);
        rendered.current = { generation: pdf.generation, scale };
      } catch (error) {
        if (!cancelled && (error as { name?: string }).name !== "RenderingCancelledException") reportError(error);
      }
    })();
    return () => {
      cancelled = true;
      task?.cancel();
    };
  }, [pdf, index, scale, visible]);

  return (
    <div
      className="absolute bg-white"
      aria-label={pdf ? `Seite ${index + 1}` : "Leere Seite"}
      style={{
        left: rect.x, top: rect.y, width: rect.w, height: rect.h,
        boxShadow: "4px 5px 0 rgb(0 0 0 / 0.35)", outline: "1px solid rgb(215 215 215)",
      }}
    >
      {pdf && <canvas ref={canvas} className="block h-full w-full" />}
    </div>
  );
}

/** CSS-Pixel einer Seite bei Zoom 1 → PDF-Punkte. */
const PX_TO_PT = 72 / 96;

/** Hervorhebung nach „Im PDF zeigen“: Seite (ab 0) und Rechteck in PDF-Punkten. */
interface Flash {
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
  seq: number;
}

/**
 * PDF-Vorschau (ersetzt `PDFPreviewPanel`): Zoom, Verschieben, Seiten nur bei Bedarf rendern.
 * Strg/⌘+Klick springt zum Eintrag an dieser Stelle, „Im PDF zeigen“ hierher (SyncTeX).
 */
export function PdfPreview() {
  const pdfVersion = useBuild((s) => s.pdfVersion);
  const running = useBuild((s) => s.running);
  const projectDir = useProject((s) => s.snapshot?.dir ?? null);
  const dark = useSettings((s) => s.settings.darkMode);
  const target = useBuild((s) => s.target);
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const [flash, setFlash] = useState<Flash | null>(null);
  const shownTarget = useRef(0);
  const [pdf, setPdf] = useState<Pdf | null>(null);
  const [zoom, setZoomState] = useState(INITIAL_ZOOM);
  const fitWidth = useRef(true);
  const [view, setView] = useState({ w: 0, h: 0, x: 0, y: 0 });
  const pendingScroll = useRef<{ x: number; y: number } | null>(null);
  const generation = useRef(0);

  const pageW = pdf ? pdf.w : [A4.w];
  const pageH = pdf ? pdf.h : [A4.h];
  const current = layout(pageW, pageH, zoom, view.w, view.h);
  const currentRef = useRef<Layout>(current);
  currentRef.current = current;
  const zoomRef = useRef(zoom);
  zoomRef.current = zoom;

  // PDF laden: nach jedem erfolgreichen Build; ohne PDF (oder anderes Projekt) leeres A4-Blatt.
  useEffect(() => {
    let alive = true;
    if (pdfVersion === 0 || !inTauri()) {
      setPdf((old) => {
        void old?.doc.destroy();
        return null;
      });
      return;
    }
    void (async () => {
      try {
        const bytes = await ipc.previewPdf();
        if (!alive) return;
        if (bytes.length === 0) {
          setPdf(null);
          return;
        }
        const doc = await loadPdf(bytes);
        const w: number[] = [];
        const h: number[] = [];
        for (let i = 1; i <= doc.numPages; i++) {
          const vp = (await doc.getPage(i)).getViewport({ scale: 96 / 72 });
          w.push(vp.width);
          h.push(vp.height);
        }
        if (!alive) {
          void doc.destroy();
          return;
        }
        generation.current++;
        setPdf((old) => {
          void old?.doc.destroy();
          return { doc, w, h, generation: generation.current };
        });
      } catch (error) {
        reportError(error, "PDF konnte nicht angezeigt werden");
      }
    })();
    return () => {
      alive = false;
    };
  }, [pdfVersion, projectDir]);

  /** Zoomen und den Punkt unter `anchor` festhalten (ohne Anker: Mitte). */
  const zoomTo = useCallback((next: number, anchor?: { x: number; y: number }) => {
    const el = scroller.current;
    const z = clampZoom(next);
    if (!el || Math.abs(z - zoomRef.current) < 1e-4) return;
    const vw = el.clientWidth;
    const vh = el.clientHeight;
    const before = currentRef.current;
    const after = layout(pageW, pageH, z, vw, vh);
    pendingScroll.current = anchoredScroll(before, after, { x: el.scrollLeft, y: el.scrollTop },
      anchor ?? { x: vw / 2, y: vh / 2 }, { w: vw, h: vh });
    setZoomState(z);
  }, [pageW, pageH]);

  const applyFit = useCallback(() => {
    const el = scroller.current;
    if (!el || el.clientWidth <= 0) return;
    // Oberkante bleibt stehen, horizontal zur Mitte hin.
    zoomTo(fitZoom(el.clientWidth, pageW), { x: el.clientWidth / 2, y: 0 });
  }, [zoomTo, pageW]);

  const setZoom = (z: number) => {
    fitWidth.current = false;
    zoomTo(z);
  };
  const fit = () => {
    fitWidth.current = true;
    applyFit();
  };
  const step = (zoomIn: boolean) => setZoom(nextPreset(zoomRef.current, zoomIn));

  // Größe beobachten; bei „Seitenbreite“ mitzoomen.
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      setView((v) => ({ ...v, w: el.clientWidth, h: el.clientHeight }));
      if (fitWidth.current) applyFit();
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [applyFit]);

  // Neues PDF: Breite neu anpassen, falls aktiv.
  useEffect(() => {
    if (fitWidth.current) applyFit();
  }, [pdf, applyFit]);

  useLayoutEffect(() => {
    const el = scroller.current;
    const s = pendingScroll.current;
    if (!el || !s) return;
    pendingScroll.current = null;
    el.scrollLeft = s.x;
    el.scrollTop = s.y;
  }, [zoom]);

  // Strg/⌘ + Mausrad zoomt (nicht-passiver Listener, damit die Seite nicht scrollt).
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!(isMac() ? e.metaKey || e.ctrlKey : e.ctrlKey)) return;
      e.preventDefault();
      fitWidth.current = false;
      const rect = el.getBoundingClientRect();
      const rotation = e.deltaMode === 1 ? e.deltaY / 3 : e.deltaY / 100;
      zoomTo(wheelZoom(zoomRef.current, rotation), { x: e.clientX - rect.left, y: e.clientY - rect.top });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [zoomTo]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    const mod = isMac() ? e.metaKey : e.ctrlKey;
    if (!mod || e.altKey) return;
    const k = e.key;
    let handled = true;
    if (k === "+" || k === "=") step(true);
    else if (k === "-") step(false);
    else if (k === "0") fit();
    else if (k === "1") setZoom(1);
    else handled = false;
    if (handled) {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  // „Im PDF zeigen“: zur Stelle scrollen (etwa ein Drittel unter den oberen Rand) und sie
  // kurz hervorheben. Wartet, bis PDF und Fenstergröße bekannt sind.
  useEffect(() => {
    const el = scroller.current;
    if (!el || !target || !pdf || view.w <= 0 || target.seq === shownTarget.current) return;
    const i = target.page - 1;
    const rect = current.pages[i];
    if (!rect || i >= pdf.w.length) return;
    shownTarget.current = target.seq;
    const sx = rect.w / (pdf.w[i] * PX_TO_PT);
    const sy = rect.h / (pdf.h[i] * PX_TO_PT);
    const top = rect.y + target.y * sy;
    const left = rect.x + target.x * sx;
    el.scrollTop = Math.max(0, top - el.clientHeight / 3);
    if (left < el.scrollLeft || left > el.scrollLeft + el.clientWidth - 40) {
      el.scrollLeft = Math.max(0, left - 40);
    }
    setFlash({ page: i, x: target.x, y: target.y, w: target.width, h: target.height, seq: target.seq });
  }, [target, pdf, current, view.w]);

  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => setFlash((f) => (f?.seq === flash.seq ? null : f)), 2000);
    return () => clearTimeout(t);
  }, [flash]);

  /** Punkt im Fenster → Seite (ab 1) und Koordinaten in PDF-Punkten, falls auf einer Seite. */
  const pdfPoint = (clientX: number, clientY: number) => {
    const box = content.current?.getBoundingClientRect();
    if (!box || !pdf) return null;
    const px = clientX - box.left;
    const py = clientY - box.top;
    const i = current.pages.findIndex((r) => px >= r.x && px <= r.x + r.w && py >= r.y && py <= r.y + r.h);
    if (i < 0 || i >= pdf.w.length) return null;
    const r = current.pages[i];
    return {
      page: i + 1,
      x: ((px - r.x) / r.w) * pdf.w[i] * PX_TO_PT,
      y: ((py - r.y) / r.h) * pdf.h[i] * PX_TO_PT,
    };
  };

  // Ziehen verschiebt die Ansicht; Strg/⌘+Klick springt zum Eintrag.
  const onPointerDown = (e: React.PointerEvent) => {
    const el = scroller.current;
    if (!el || e.button !== 0) return;
    if (isMac() ? e.metaKey : e.ctrlKey) {
      const at = pdfPoint(e.clientX, e.clientY);
      if (at) {
        e.preventDefault();
        void jumpToSource(at.page, at.x, at.y);
      }
      return;
    }
    el.focus({ preventScroll: true });
    const start = { x: e.clientX, y: e.clientY, sx: el.scrollLeft, sy: el.scrollTop };
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => {
      el.scrollLeft = start.sx - (ev.clientX - start.x);
      el.scrollTop = start.sy - (ev.clientY - start.y);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const scale = renderScale(zoom, window.devicePixelRatio || 1);
  const top = view.y - 200;
  const bottom = view.y + view.h + 200;
  const mod = isMac() ? "⌘" : "Strg+";

  return (
    <section aria-label="PDF-Vorschau" className="relative flex min-h-0 min-w-0 flex-1 border-l border-line">
      {running && (
        <div role="progressbar" aria-label="PDF wird erzeugt"
          className="absolute inset-x-0 top-0 z-10 h-[3px] overflow-hidden bg-accent/20">
          <div className="h-full w-1/3 animate-[busy_1.1s_ease-in-out_infinite] bg-accent" />
        </div>
      )}
      <div
        ref={scroller}
        tabIndex={0}
        onKeyDown={onKeyDown}
        onPointerDown={onPointerDown}
        onDoubleClick={(e) => {
          if (!(isMac() ? e.metaKey : e.ctrlKey)) fit();
        }}
        onScroll={(e) => {
          const el = e.currentTarget;
          setView((v) => ({ ...v, x: el.scrollLeft, y: el.scrollTop }));
        }}
        className="min-h-0 min-w-0 flex-1 cursor-grab overflow-auto outline-none active:cursor-grabbing"
        style={{ background: dark ? "rgb(46 48 52)" : "rgb(105 108 113)" }}
      >
        <div ref={content} className="relative" style={{ width: current.width, height: current.height }}>
          {current.pages.map((rect, i) => (
            <Page key={i} pdf={pdf} index={i} rect={rect} scale={scale}
              visible={rect.y + rect.h >= top && rect.y <= bottom} />
          ))}
          {flash && pdf && current.pages[flash.page] && (() => {
            const r = current.pages[flash.page];
            const sx = r.w / (pdf.w[flash.page] * PX_TO_PT);
            const sy = r.h / (pdf.h[flash.page] * PX_TO_PT);
            return (
              <div key={flash.seq} data-synctex-flash aria-hidden
                className="pointer-events-none absolute rounded-[3px] animate-[synctex-flash_2s_ease-out_forwards]"
                style={{
                  left: r.x + flash.x * sx - 3, top: r.y + flash.y * sy - 2,
                  width: Math.max(flash.w * sx, 12) + 6, height: Math.max(flash.h * sy, 8) + 4,
                  background: "color-mix(in srgb, var(--accent) 22%, transparent)",
                  outline: "2px solid color-mix(in srgb, var(--accent) 70%, transparent)",
                }} />
            );
          })()}
        </div>
      </div>
      <div className="absolute right-[14px] bottom-[14px] flex items-center gap-0.5 rounded-[7px] border border-line
        bg-surface/90 px-1 py-[3px] shadow-[0_2px_0_rgb(0_0_0/0.16)]">
        <button type="button" title={`Verkleinern (${mod}−)`} onClick={() => step(false)}
          className="h-[26px] min-w-[26px] rounded px-1.5 hover:bg-hover">−</button>
        <button type="button" title={`Auf 100 % setzen (${mod}1)`} onClick={() => setZoom(1)}
          className="h-[26px] w-[58px] rounded tabular-nums hover:bg-hover">{zoomLabel(zoom)}</button>
        <button type="button" title={`Vergrößern (${mod}+)`} onClick={() => step(true)}
          className="h-[26px] min-w-[26px] rounded px-1.5 hover:bg-hover">+</button>
        <button type="button" title={`An Seitenbreite anpassen (${mod}0)`} onClick={fit}
          className="h-[26px] min-w-[26px] rounded px-1.5 hover:bg-hover">↔</button>
      </div>
    </section>
  );
}
