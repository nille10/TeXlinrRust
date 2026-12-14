import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// Ohne `globals: true` räumt Testing Library nicht automatisch auf.
afterEach(() => cleanup());

// jsdom kennt kein ResizeObserver; pdf.js braucht Browser-APIs, die es dort nicht gibt.
class NoResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
globalThis.ResizeObserver ??= NoResizeObserver as unknown as typeof ResizeObserver;
// jsdom scrollt nicht.
Element.prototype.scrollIntoView ??= () => {};

vi.mock("../lib/pdf", () => ({
  loadPdf: () => Promise.reject(new Error("kein pdf.js in Tests")),
  pdfThumbnail: () => Promise.reject(new Error("kein pdf.js in Tests")),
}));

// jsdom misst keine Textbereiche; CodeMirror misst im nächsten Animation-Frame.
const noRects = () => Object.assign([], { item: () => null }) as unknown as DOMRectList;
Range.prototype.getClientRects ??= noRects;
Range.prototype.getBoundingClientRect ??= () => new DOMRect();
