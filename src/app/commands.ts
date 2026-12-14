/**
 * Verteilt Menü-Ereignisse und Tastenkürzel auf die Befehle.
 *
 * Kürzel stehen sowohl im nativen Menü als auch hier. Je nach System erreicht ein Kürzel nur
 * das Menü oder nur die Webansicht; kommen beide an, wird der zweite Aufruf innerhalb kurzer
 * Zeit verworfen.
 */
import * as A from "./actions";
import { isMac } from "../lib/platform";
import { useView, type Area } from "../state/view";
import { useFeatures } from "../state/features";
import { useKi } from "../ki/store";
import { editorFocused, runEditorCommand } from "../editor/editorBridge";

const AREAS: Record<string, Area> = {
  "view.tree": "tree",
  "view.images": "images",
  "view.formalities": "formalities",
  "view.sources": "sources",
};

/** Fokus liegt in einem Textfeld (dort gehören Rückgängig & Co. dem Feld). */
export function inTextInput(el: Element | null = document.activeElement): boolean {
  if (!el) return false;
  if (el.closest(".cm-editor")) return true;
  const tag = el.tagName;
  return tag === "TEXTAREA" || (tag === "INPUT" && !["checkbox", "radio", "button", "color"].includes(
    (el as HTMLInputElement).type)) || (el as HTMLElement).isContentEditable;
}

/** Fokus liegt in der Gliederung. */
export function inOutline(el: Element | null = document.activeElement): boolean {
  return !!el?.closest("[data-outline-tree]") && !inTextInput(el);
}

function textUndo(redo: boolean): boolean {
  const el = document.activeElement;
  if (!el || !inTextInput(el)) return false;
  if (el.closest(".cm-editor")) return runEditorCommand(redo ? "redo" : "undo");
  return document.execCommand(redo ? "redo" : "undo");
}

const HANDLERS: Record<string, () => void> = {
  "project.new": A.newProject,
  "project.open": () => void A.openProject(),
  "project.import": () => void A.importLegacy(),
  "project.importTex": () => void A.importTex(),
  "project.save": () => void A.saveProject(),
  "project.saveAs": A.saveProjectAs,
  "project.exportXml": () => void A.exportLegacy("xml"),
  "project.exportJson": () => void A.exportLegacy("json"),
  "project.close": () => void A.closeProject(),
  "export.tex": () => void A.exportTex(),
  "export.pdf": () => void A.exportPdf(),
  "app.quit": () => void A.quit(),
  "edit.undo": () => {
    if (!textUndo(false)) void A.undo();
  },
  "edit.redo": () => {
    if (!textUndo(true)) void A.redo();
  },
  "column.add": A.addColumn,
  "search.open": () => useView.getState().setSearchOpen(true),
  "outline.addSibling": () => void A.addSibling(),
  "outline.addChild": () => void A.addChild(),
  "outline.addRoot": () => void A.addRoot(),
  "outline.delete": () => void A.deleteEntries(),
  "outline.promote": () => void A.promote(),
  "outline.demote": () => void A.demote(),
  "outline.rename": A.renameCurrent,
  "outline.toggle": A.toggleCurrent,
  "outline.expandAll": A.expandAll,
  "outline.collapseAll": A.collapseAll,
  "view.togglePreview": () => useView.getState().togglePreview(),
  build: () => void A.build(),
  "view.showInPdf": () => void A.showInPdf(editorFocused()),
  "settings.open": () => useView.getState().setSettingsOpen(true),
  "ki.toggle": () => {
    if (useFeatures.getState().kiChat) useKi.getState().toggle();
  },
};

const recent = new Map<string, { at: number; source: "menu" | "key" }>();
const DEDUPE_MS = 400;

/**
 * Führt einen Befehl aus (Menü oder Kürzel). Kommt derselbe Befehl kurz nacheinander über
 * Menü *und* Tastatur, zählt nur der erste; mehrfaches Drücken derselben Taste bleibt möglich.
 */
export function runCommand(id: string, source: "menu" | "key" = "menu"): boolean {
  const now = performance.now();
  const last = recent.get(id);
  recent.set(id, { at: now, source });
  if (last && last.source !== source && now - last.at < DEDUPE_MS) return true;
  if (id in AREAS) {
    useView.getState().setArea(AREAS[id]);
    return true;
  }
  const handler = HANDLERS[id];
  if (!handler) return false;
  handler();
  return true;
}

/** Ordnet eine Tastenkombination einem Befehl zu (nur globale Kürzel). */
export function commandForKey(e: KeyboardEvent, mac: boolean = isMac()): string | null {
  const mod = mac ? e.metaKey : e.ctrlKey;
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  if (e.key === "F5") return "build";
  if (mod && !e.altKey) {
    if (e.shiftKey) {
      if (key === "s") return "project.saveAs";
      if (key === "n") return "column.add";
      if (key === "z" && mac) return "edit.redo";
    } else {
      switch (key) {
        case "n": return "project.new";
        case "o": return "project.open";
        case "s": return "project.save";
        case "l": return "export.tex";
        case "e": return "export.pdf";
        case "q": return "app.quit";
        case "z": return "edit.undo";
        case "y": return "edit.redo";
        case "b": return "build";
        case "j": return "view.showInPdf";
        case "k": return useFeatures.getState().kiChat ? "ki.toggle" : null;
        case ",": return "settings.open";
        case "1": return "view.tree";
        case "2": return "view.images";
        case "3": return "view.formalities";
        case "4": return "view.sources";
      }
    }
  }
  // Wie in Java mit der Strg-Taste (auch unter macOS).
  if (e.ctrlKey && !e.altKey && !e.metaKey) {
    if (!e.shiftKey && key === "w") return "outline.addSibling";
    if (e.shiftKey && key === "r") return "outline.addRoot";
    // Strg+Umschalt+Enter: in der Gliederung alles auf-/zuklappen (Baum-Kürzel), sonst
    // „Neuer Untereintrag“ (Menü-Kürzel der Java-Version).
    if (e.shiftKey && key === "Enter" && !(inOutline() && !mac)) return "outline.addChild";
  }
  return null;
}

/** Neuladen der Webansicht (F5, Strg/Cmd+R) – in der fertigen App nie gewollt. */
function isReload(e: KeyboardEvent): boolean {
  return e.key === "F5" || ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "r");
}

/**
 * Globaler Tastatur-Handler. Er verhindert auch das Neuladen der Webansicht; das geschieht hier
 * und nicht in einem eigenen Listener, weil dessen `preventDefault()` sonst F5 (Build)
 * verschlucken würde.
 */
export function handleGlobalKey(e: KeyboardEvent, blockReload: boolean = import.meta.env.PROD): void {
  if (!e.defaultPrevented && !document.querySelector("dialog[open]")) {
    const id = commandForKey(e);
    if (id) {
      // In Textfeldern gehören Rückgängig/Wiederholen dem Feld (siehe HANDLERS).
      e.preventDefault();
      runCommand(id, "key");
      return;
    }
  }
  if (blockReload && isReload(e)) e.preventDefault();
}
