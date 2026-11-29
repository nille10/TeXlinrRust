/** Zoom und Seitenanordnung der PDF-Vorschau (Java: `PDFPreviewPanel`). */

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 4;
export const ZOOM_PRESETS = [0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1, 1.25, 1.5, 1.75, 2, 3, 4];
export const WHEEL_ZOOM_BASE = 1.12;
export const PAGE_MARGIN = 24;
export const INITIAL_ZOOM = 0.48;
/** A4 in px bei 96 dpi (Platzhalter ohne PDF). */
export const A4 = { w: (210 / 25.4) * 96, h: (297 / 25.4) * 96 };
/** Obergrenze der Render-Auflösung in dpi. */
export const MAX_RENDER_DPI = 220;

export const clampZoom = (z: number) => Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, z));

export function nextPreset(zoom: number, zoomIn: boolean): number {
  if (zoomIn) {
    for (const p of ZOOM_PRESETS) if (p > zoom + 0.005) return p;
    return MAX_ZOOM;
  }
  for (let i = ZOOM_PRESETS.length - 1; i >= 0; i--) {
    if (ZOOM_PRESETS[i] < zoom - 0.005) return ZOOM_PRESETS[i];
  }
  return MIN_ZOOM;
}

/** Mausrad mit Strg/⌘: stufenlos, 1,12 pro Raste. `rotation` > 0 heißt zum Benutzer hin (verkleinern). */
export const wheelZoom = (zoom: number, rotation: number) => clampZoom(zoom * WHEEL_ZOOM_BASE ** -rotation);

export const fitZoom = (viewportWidth: number, pageWidths: number[]) =>
  (viewportWidth - PAGE_MARGIN * 2) / Math.max(1, ...pageWidths);

export const zoomLabel = (zoom: number) => `${Math.round(zoom * 100)} %`;

export interface PageRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Layout {
  contentW: number;
  contentH: number;
  originX: number;
  originY: number;
  pages: PageRect[];
  /** Größe der Zeichenfläche (mindestens der sichtbare Bereich). */
  width: number;
  height: number;
}

/** Seiten untereinander, zentriert; Abstand max(6, 16·Zoom), Rand 24 px. */
export function layout(pageW: number[], pageH: number[], zoom: number, viewW: number, viewH: number): Layout {
  const gap = Math.max(6, Math.round(16 * zoom));
  const ws = pageW.map((w) => Math.max(1, Math.round(w * zoom)));
  const hs = pageH.map((h) => Math.max(1, Math.round(h * zoom)));
  const offsets: number[] = [];
  let y = 0;
  hs.forEach((h) => {
    offsets.push(y);
    y += h + gap;
  });
  const contentW = Math.max(0, ...ws);
  const contentH = Math.max(1, y - gap);
  const width = Math.max(viewW, contentW + PAGE_MARGIN * 2);
  const height = Math.max(viewH, contentH + PAGE_MARGIN * 2);
  const originX = Math.max(PAGE_MARGIN, Math.floor((width - contentW) / 2));
  const originY = Math.max(PAGE_MARGIN, Math.floor((height - contentH) / 2));
  return {
    contentW, contentH, originX, originY, width, height,
    pages: ws.map((w, i) => ({ x: originX + Math.floor((contentW - w) / 2), y: originY + offsets[i], w, h: hs[i] })),
  };
}

/**
 * Neue Scrollposition, damit der Dokumentpunkt unter `anchor` (im sichtbaren Bereich) nach dem
 * Zoomen an derselben Stelle bleibt.
 */
export function anchoredScroll(
  before: Layout, after: Layout, scroll: { x: number; y: number }, anchor: { x: number; y: number },
  view: { w: number; h: number },
): { x: number; y: number } {
  const fx = (scroll.x + anchor.x - before.originX) / Math.max(1, before.contentW);
  const fy = (scroll.y + anchor.y - before.originY) / Math.max(1, before.contentH);
  const x = Math.round(after.originX + fx * after.contentW - anchor.x);
  const y = Math.round(after.originY + fy * after.contentH - anchor.y);
  return {
    x: Math.max(0, Math.min(x, Math.max(0, after.width - view.w))),
    y: Math.max(0, Math.min(y, Math.max(0, after.height - view.h))),
  };
}

/** Render-Maßstab (Pixel je CSS-Pixel bei Zoom 1), gedeckelt und gerundet wie in Java. */
export function renderScale(zoom: number, devicePixelRatio: number): number {
  const dpi = Math.min(96 * zoom * devicePixelRatio, MAX_RENDER_DPI);
  return Math.max(12, Math.round(dpi / 12) * 12) / 96;
}
