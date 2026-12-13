/**
 * Mauszeiger beim Ziehen in der Gliederung.
 *
 * Die Gliederung zieht mit Zeigerereignissen statt mit HTML5-Drag & Drop (siehe `OutlineView`),
 * deshalb zeigt das Betriebssystem keinen eigenen Drag-Zeiger. Wir setzen ihn per CSS auf dem
 * ganzen Dokument; das funktioniert in allen drei Webansichten von Tauri (WebView2 unter Windows,
 * WKWebView unter macOS, WebKitGTK unter Linux). Der Zeiger ist ein eigenes Bild (Pfeil mit
 * Kästchen wie beim Verschieben unter Windows und in Java-Swing); kann die Webansicht es nicht
 * laden, greift der Standardzeiger `grabbing` des Systems.
 */

const ARROW_WITH_BOX =
  '<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">'
  + '<path d="M1.5 1.5v17l4.2-3.9 3 6.8 2.6-1.1-3-6.6h5.8z" fill="#fff" stroke="#000" '
  + 'stroke-width="1" stroke-linejoin="round"/>'
  + '<rect x="12.5" y="19.5" width="11" height="8" fill="#fff" stroke="#000" stroke-width="1" '
  + 'stroke-dasharray="2 1"/></svg>';

export const DRAG_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(ARROW_WITH_BOX)}") 1 1, grabbing`;
/** Über einer Stelle, an der nicht abgelegt werden kann. */
export const NO_DROP_CURSOR = "no-drop";

const CLASS = "tx-dragging";

/** Drag-Zeiger einschalten bzw. wechseln (`allowed = false` → Verbotszeichen). */
export function setDragCursor(allowed: boolean, root: HTMLElement = document.documentElement) {
  root.classList.add(CLASS);
  root.style.setProperty("--tx-drag-cursor", allowed ? DRAG_CURSOR : NO_DROP_CURSOR);
}

export function clearDragCursor(root: HTMLElement = document.documentElement) {
  root.classList.remove(CLASS);
  root.style.removeProperty("--tx-drag-cursor");
}
