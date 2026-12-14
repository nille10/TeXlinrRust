/**
 * Alle Befehle der App an einer Stelle. Menü, Werkzeugleiste und Tastenkürzel rufen dieselben
 * Funktionen auf (Java: `FileActions`, `OutlineActions`, `EditActions`, `BuildAction`).
 */
import { inTauri, ipc, type ImportReport, type OutlineUpdate, type Snapshot } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { flushPending } from "../lib/pending";
import { useBuild } from "../state/build";
import { ancestors, coreSelection, currentNode, findNode, useProject } from "../state/project";
import { cursorLine, showLine } from "../editor/editorBridge";
import { useToasts } from "../state/toast";
import { useView } from "../state/view";

const status = (text: string) => useView.getState().setStatus(text);
const info = (text: string) => useToasts.getState().push("info", text);

async function guarded<T>(fn: () => Promise<T>, context?: string): Promise<T | undefined> {
  try {
    return await fn();
  } catch (error) {
    reportError(error, context);
    return undefined;
  }
}

// ── Projekt ─────────────────────────────────────────────────────────────────

function loaded(snapshot: Snapshot | null) {
  if (!snapshot) return;
  useProject.getState().load(snapshot);
  useBuild.getState().reset();
  useView.getState().setArea("tree");
  status("Bereit");
  void refreshRecent();
}

export async function refreshRecent() {
  const state = await guarded(() => ipc.projectState());
  if (state) useProject.getState().setRecent(state.recent);
}

/** Beim Start: zuletzt geöffnetes Projekt wieder öffnen (Java: `tryImportLastEditedFile`). */
export async function restoreLastProject() {
  if (!inTauri()) return;
  const state = await guarded(() => ipc.projectState());
  if (!state) return;
  useProject.getState().setRecent(state.recent);
  if (state.snapshot) {
    loaded(state.snapshot);
    return;
  }
  const snapshot = await guarded(() => ipc.projectRestoreLast());
  loaded(snapshot ?? null);
}

export const newProject = () => useView.getState().setPrompt({ kind: "newProject" });

export async function createProject(name: string) {
  await flushPending();
  loaded((await guarded(() => ipc.projectNew(name), "Projekt konnte nicht angelegt werden")) ?? null);
}

export async function openProject() {
  await flushPending();
  loaded((await guarded(() => ipc.projectOpen(), "Projekt konnte nicht geöffnet werden")) ?? null);
}

export async function openRecent(path: string) {
  await flushPending();
  loaded((await guarded(() => ipc.projectOpenRecent(path), "Projekt konnte nicht geöffnet werden")) ?? null);
}

export async function importLegacy() {
  await flushPending();
  showImportReport(await guarded(() => ipc.projectImport(), "Import fehlgeschlagen"));
}

/** Neues Projekt aus einer .tex-Datei (Gegenstück zum LaTeX-Export). */
export async function importTex() {
  await flushPending();
  showImportReport(await guarded(() => ipc.projectImportTex(), "Import fehlgeschlagen"));
}

function showImportReport(report: ImportReport | null | undefined) {
  if (!report) return;
  loaded(report.snapshot);
  if (report.warnings.length > 0 || report.copiedImages.length > 0) {
    useView.getState().setPrompt({
      kind: "importReport",
      warnings: report.warnings,
      copiedImages: report.copiedImages,
    });
  }
}

function savedStatus() {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  status(`Zuletzt gespeichert: ${p(d.getDate())}.${p(d.getMonth() + 1)}.${d.getFullYear()} `
    + `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`);
}

export async function saveProject() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  const snapshot = await guarded(() => ipc.projectSave(), "Speichern fehlgeschlagen");
  if (snapshot) {
    useProject.getState().setSnapshot(snapshot);
    savedStatus();
  }
}

export function saveProjectAs() {
  const snap = useProject.getState().snapshot;
  if (!snap) return;
  useView.getState().setPrompt({ kind: "saveAs", suggestion: `${snap.name} Kopie` });
}

export async function saveProjectAsNamed(name: string) {
  await flushPending();
  const snapshot = await guarded(() => ipc.projectSaveAs(name), "Speichern unter fehlgeschlagen");
  if (snapshot) {
    loaded(snapshot);
    savedStatus();
  }
}

export async function closeProject() {
  await flushPending();
  const closed = await guarded(() => ipc.projectClose());
  if (closed) {
    useProject.getState().load(null);
    useBuild.getState().reset();
    status("Bereit");
    void refreshRecent();
  }
}

export async function exportLegacy(format: "xml" | "json") {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  const path = await guarded(() => ipc.projectExportLegacy(format), "Export fehlgeschlagen");
  if (path) status(`Exportiert: ${path}`);
}

export async function quit() {
  await flushPending();
  await guarded(() => ipc.appQuit());
}

// ── Build und Export ────────────────────────────────────────────────────────

export async function build() {
  if (!useProject.getState().snapshot || useBuild.getState().running) return;
  await flushPending();
  const b = useBuild.getState();
  b.setRunning(true);
  status("PDF wird erzeugt …");
  const report = await guarded(() => ipc.buildStart(), "Build fehlgeschlagen");
  b.setRunning(false);
  if (!report) {
    status("Bereit");
    return;
  }
  if (report.success) {
    b.succeeded();
    status("PDF aktualisiert");
  } else {
    status(report.cancelled ? "Build abgebrochen" : "Kompilierung fehlgeschlagen");
    if (!report.cancelled) b.setFailed(report);
  }
}

// ── SyncTeX: zwischen PDF und Gliederung springen ───────────────────────────

/**
 * Strg/⌘+Klick in die Vorschau: den Eintrag an dieser Stelle wählen und den Cursor in die
 * passende Zeile seiner Notiz setzen. `x`/`y` in PDF-Punkten ab der linken oberen Ecke.
 */
export async function jumpToSource(page: number, x: number, y: number) {
  const pos = await guarded(() => ipc.synctexEdit(page, x, y), "Sprung ins Dokument fehlgeschlagen");
  if (pos === undefined) return;
  const p = useProject.getState();
  if (!pos || !p.snapshot || !findNode(p.snapshot.root, pos.node)) {
    status("Zu dieser Stelle im PDF gehört kein Eintrag");
    return;
  }
  useView.getState().setArea("tree");
  ancestors(p.snapshot.root, pos.node).forEach((id) => {
    if (id !== p.snapshot!.root.id) p.setExpanded(id, true);
  });
  p.select([pos.node], pos.node);
  showLine(pos.node, pos.line ?? 0);
  const title = findNode(p.snapshot.root, pos.node)?.title ?? "";
  status(pos.line === null ? `Eintrag „${title}“` : `Eintrag „${title}“, Zeile ${pos.line + 1}`);
}

/**
 * „Im PDF zeigen“ (Strg/⌘+J): mit `fromEditor` die Zeile der Notiz, in der der Cursor steht,
 * sonst die Überschrift des gewählten Eintrags in der Vorschau zeigen.
 */
export async function showInPdf(fromEditor = false) {
  const node = currentNode();
  if (!node) {
    status("Erst einen Eintrag wählen");
    return;
  }
  if (useBuild.getState().pdfVersion === 0) {
    status("Noch kein PDF – erst bauen (F5)");
    return;
  }
  const line = fromEditor ? cursorLine(node.id) : null;
  const at = await guarded(() => ipc.synctexView(node.id, line), "Sprung ins PDF fehlgeschlagen");
  if (at === undefined) return;
  if (!at) {
    status(`„${node.title}“ steht nicht im zuletzt gebauten PDF – neu bauen (F5)`);
    return;
  }
  if (!useView.getState().previewVisible) useView.getState().togglePreview();
  useBuild.getState().showInPdf(at);
  status(`Seite ${at.page}`);
}

export async function exportTex() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  const path = await guarded(() => ipc.exportTex(), "Export fehlgeschlagen");
  if (path) status(`LaTeX exportiert: ${path}`);
}

export async function exportPdf() {
  if (!useProject.getState().snapshot || useBuild.getState().running) return;
  await flushPending();
  const b = useBuild.getState();
  b.setRunning(true);
  status("PDF wird erzeugt …");
  const result = await guarded(() => ipc.exportPdf(), "Export fehlgeschlagen");
  b.setRunning(false);
  if (!result) {
    status("Bereit");
    return;
  }
  if (result.report.success) b.succeeded();
  else if (!result.report.cancelled) b.setFailed(result.report);
  status(result.saved ? `PDF gespeichert: ${result.saved}` : "Bereit");
}

// ── Gliederung ──────────────────────────────────────────────────────────────

export function applyOutline(update: OutlineUpdate | null | undefined) {
  if (!update) return;
  useProject.getState().applyUpdate(update);
  if (update.outcome.status) status(update.outcome.status);
  void refreshAbilities();
}

export async function refreshAbilities() {
  if (!useProject.getState().snapshot) return;
  const a = await guarded(() => ipc.outlineAbilities({ selection: coreSelection() }));
  if (a) useProject.getState().setAbilities(a);
}

type OutlineCall = (a: { selection: number[] }) => Promise<OutlineUpdate>;

async function outline(call: OutlineCall) {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  applyOutline(await guarded(() => call({ selection: coreSelection() })));
}

export const addRoot = () => outline(ipc.outlineAddRoot);
export const addSibling = () => outline(ipc.outlineAddSibling);
export const addChild = () => outline(ipc.outlineAddChild);
export const deleteEntries = () => outline(ipc.outlineDelete);
export const promote = () => outline(ipc.outlinePromote);
export const demote = () => outline(ipc.outlineDemote);

export async function moveEntries(nodes: number[], target: number, index: number | null) {
  await flushPending();
  applyOutline(await guarded(() => ipc.outlineMove(nodes, target, index)));
}

export async function undo() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  applyOutline(await guarded(() => ipc.historyUndo()));
}

export async function redo() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  applyOutline(await guarded(() => ipc.historyRedo()));
}

export async function copyEntries() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  await guarded(() => ipc.outlineCopy({ selection: coreSelection() }));
}

export async function cutEntries() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  applyOutline(await guarded(() => ipc.outlineCut({ selection: coreSelection() })));
}

export async function pasteEntries() {
  if (!useProject.getState().snapshot) return;
  await flushPending();
  applyOutline(await guarded(() => ipc.outlinePaste({ selection: coreSelection() })));
}

export function toggleCurrent() {
  const node = currentNode();
  if (!node || node.children.length === 0) return;
  const p = useProject.getState();
  p.setExpanded(node.id, !p.expanded.has(node.id));
}

/** Strg+Umschalt+Enter im Baum: ist etwas aufgeklappt, alles zuklappen, sonst alles auf. */
export function toggleAll() {
  const p = useProject.getState();
  if (p.expanded.size > 0) p.collapseAll();
  else p.expandAll();
}

export const expandAll = () => useProject.getState().expandAll();
export const collapseAll = () => useProject.getState().collapseAll();

export function renameCurrent() {
  const node = currentNode();
  if (node) useProject.getState().setEditing(node.id);
}

export async function setTitle(id: number, title: string) {
  const snapshot = await guarded(() => ipc.nodeSetTitle(id, title));
  if (snapshot) useProject.getState().setSnapshot(snapshot);
}

export async function setDocumentTitle(title: string) {
  const snapshot = await guarded(() => ipc.documentSetTitle(title));
  if (snapshot) useProject.getState().setSnapshot(snapshot);
}

export const addColumn = () => {
  if (useProject.getState().snapshot) useView.getState().setPrompt({ kind: "addColumn" });
};

export async function createColumn(title: string, type: "CHECKBOX" | "TEXTFIELD") {
  const snapshot = await guarded(() => ipc.columnAdd(title, type));
  if (snapshot) useProject.getState().setSnapshot(snapshot);
}

export async function renameColumn(id: number, title: string) {
  const snapshot = await guarded(() => ipc.columnRename(id, title));
  if (snapshot) useProject.getState().setSnapshot(snapshot);
}

export async function removeColumn(id: number) {
  const snapshot = await guarded(() => ipc.columnRemove(id));
  if (snapshot) useProject.getState().setSnapshot(snapshot);
}

export function nodeTitle(id: number): string {
  const snap = useProject.getState().snapshot;
  return snap ? (findNode(snap.root, id)?.title ?? "") : "";
}

export { info };
