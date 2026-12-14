/**
 * Typisierte Aufrufe der Rust-Kommandos. Nur diese Datei kennt die Kommandonamen.
 */
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Fehler, wie ihn Rust serialisiert (`AppError`). */
export interface AppError {
  code: string;
  message: string;
}

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as AppError).code === "string" &&
    typeof (value as AppError).message === "string"
  );
}

/** Wandelt beliebige Fehler (Rust, JS) in ein `AppError` um. */
export function toAppError(error: unknown): AppError {
  if (isAppError(error)) return error;
  if (error instanceof Error) return { code: "frontend", message: error.message };
  return { code: "unknown", message: String(error) };
}

export interface AppSettings {
  darkMode: boolean;
  fullscreen: boolean;
  selectAfterDelete: boolean;
  showIcon: boolean;
  accent: string;
  accentDark: string;
  accentLight: string;
  recentProjects: string[];
  texDirectory: string | null;
}

export const DEFAULT_SETTINGS: AppSettings = {
  darkMode: false,
  fullscreen: false,
  selectAfterDelete: true,
  showIcon: true,
  accent: "#204AEA",
  accentDark: "#1634B8",
  accentLight: "#DCE4FD",
  recentProjects: [],
  texDirectory: null,
};

/** Eingeschaltete Cargo-Features (`app_features`). */
export interface Features {
  kiChat: boolean;
}

// ── KI-Assistent (nur mit Feature `ki-chat`) ───────────────────────────────

export interface KiConfig {
  baseUrl: string;
  model: string;
}

export interface KiTokenStatus {
  /** `••••abcd` oder `null`, wenn kein Token hinterlegt ist. Den Token selbst sieht die Oberfläche nie. */
  masked: string | null;
}

export interface KiChatMessage {
  role: "user" | "assistant";
  content: string;
}

/** Sichtbar angezeigter Kontext, der mit der Frage geht. */
export interface KiChatContext {
  title: string;
  text: string;
  selection: boolean;
  /** Vorhandene Quellen-Schlüssel; die KI darf nur diese zitieren. */
  citeKeys: string[];
}

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  logDir: string;
}

// ── Projekt und Gliederung ──────────────────────────────────────────────────

export type NodeId = number;
export type ColumnId = number;
export type ColumnType = "CHECKBOX" | "TEXTFIELD";
export type ColumnValue = boolean | string;

export interface Column {
  id: ColumnId;
  title: string;
  type: ColumnType;
}

export interface TreeNode {
  id: NodeId;
  title: string;
  content: string;
  values: ColumnValue[];
  titleWarning: boolean;
  children: TreeNode[];
}

export interface Snapshot {
  name: string;
  dir: string;
  title: string;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  columns: Column[];
  root: TreeNode;
}

export interface Outcome {
  changed: boolean;
  selection: NodeId[] | null;
  edit: NodeId | null;
  expand: NodeId[];
  status: string | null;
}

export interface OutlineUpdate {
  snapshot: Snapshot;
  outcome: Outcome;
}

export interface RecentProject {
  path: string;
  name: string;
  exists: boolean;
}

export interface ProjectState {
  snapshot: Snapshot | null;
  recent: RecentProject[];
}

export interface ImportReport {
  snapshot: Snapshot;
  warnings: string[];
  copiedImages: string[];
}

export interface Abilities {
  promote: boolean;
  demote: boolean;
  addChild: boolean;
}

export interface SearchHit {
  node: NodeId;
  start: number;
  length: number;
}

export interface SearchResult {
  hits: SearchHit[];
  truncated: boolean;
  order: NodeId[];
}

export interface CompletionItem {
  insert: string;
  detail: string;
}

export interface CompletionItems {
  figures: CompletionItem[];
  citations: CompletionItem[];
}

// ── Formalitäten, Quellen, Bilder ───────────────────────────────────────────

export type LatexExportMode = "STANDARD" | "EXPERT";
export type PageBreakMode = "AUTOMATIC" | "BEFORE_EACH_SECTION" | "MANUAL";

export interface LatexMetadata {
  fachbereich: string;
  abteilung: string;
  titel: string;
  artDerArbeit: string;
  autoren: string[];
  ort: string;
  betreuer: string[];
  /** Leer heißt „heute“ (\today). */
  datum: string;
}

export interface LatexSettings {
  mode: LatexExportMode;
  coverPage: boolean;
  metadata: LatexMetadata;
  pageWidth: number;
  pageUnit: string;
  pageBreakMode: PageBreakMode;
  showPageNumbers: boolean;
  logoLabel: string;
  /** Eigene Zeilen vor \begin{document} (Pakete, Befehle). */
  preamble: string;
  /** Abbildungsverzeichnis einfügen. */
  listOfFigures: boolean;
}

export interface SourceEntry {
  key: string;
  autoKey?: string;
  type: string;
  corporateAuthor: boolean;
  values: Record<string, string>;
}

export interface SourceRow {
  entry: SourceEntry;
  issues: { missing: string[]; problems: string[] };
}

export interface SourcesState {
  rows: SourceRow[];
  selected: number | null;
  preview: string;
  dirty: boolean;
}

export type SourceEdit =
  | { op: "setType"; type: string }
  | { op: "setKey"; key: string }
  | { op: "setField"; field: string; value: string }
  | { op: "setCorporateAuthor"; value: boolean }
  | { op: "regenerateKey" };

export interface BibIssue {
  key: string;
  line: number;
  message: string;
}

/** Prüfbericht vor dem Import einer .bib-Datei (`sources_import_bib_check`). */
export interface BibImportPreview {
  fileName: string;
  added: { key: string; title: string; typeLabel: string }[];
  skipped: BibIssue[];
  invalid: BibIssue[];
  notes: BibIssue[];
  fileNotes: string[];
}

export type SourcesAction =
  | { action: "add"; current: number | null }
  | { action: "duplicate"; index: number }
  | { action: "delete"; index: number }
  | { action: "edit"; index: number; change: SourceEdit };

export interface ImageRow {
  fileName: string;
  placement: string;
  widthPercent: number;
  caption: string;
  label: string;
  size: number;
  lastModified: number;
  info: string;
  latex: string;
}

export interface ImagesState {
  dir: string;
  images: ImageRow[];
  dirty: boolean;
}

export interface ImportedImages {
  state: ImagesState;
  last: string | null;
  problems: string[];
}

export interface ImageUpdate {
  fileName: string;
  placement: string;
  widthPercent: number;
  caption: string;
  label: string;
}

export interface Choice {
  name: string;
  label: string;
}

export interface UiSchema {
  sourceTypes: { name: string; label: string; fields: string[]; required: string[] }[];
  sourceFields: { name: string; label: string; tooltip: string | null; multiline: boolean }[];
  placements: Choice[];
  pageBreaks: Choice[];
}

// ── Build und TeX ───────────────────────────────────────────────────────────

export interface BuildReport {
  success: boolean;
  errors: string[];
  log: string;
  noTex: boolean;
  cancelled: boolean;
}

/** Stelle in einem Eintrag: `line` ist die Zeile der Notiz (ab 0), `null` die Überschrift. */
export interface SourcePosition {
  node: NodeId;
  line: number | null;
}

/** Stelle im PDF: Seite ab 1, Rechteck in PDF-Punkten ab der linken oberen Ecke. */
export interface PdfLocation {
  page: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ToolStatus {
  path: string | null;
  works: boolean;
  info: string;
}

export interface TexStatus {
  installation: {
    directory: string | null;
    distribution: string;
    source: string;
    latexmk: ToolStatus;
    pdflatex: ToolStatus;
    bibtex: ToolStatus;
    biber: ToolStatus;
  };
  userDirectory: string | null;
}

/** `true`, wenn die Oberfläche in Tauri läuft (und nicht z. B. im Vite-Browser oder in Tests). */
export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toAppError(error);
  }
}

async function bytes(command: string, args?: Record<string, unknown>): Promise<Uint8Array> {
  const result = await call<ArrayBuffer | number[]>(command, args);
  return result instanceof ArrayBuffer ? new Uint8Array(result) : new Uint8Array(result);
}

type Sel = { selection: NodeId[] };

export const ipc = {
  appInfo: () => call<AppInfo>("app_info"),
  appFeatures: () => call<Features>("app_features"),
  kiConfigGet: () => call<KiConfig>("ki_config_get"),
  kiConfigSet: (config: KiConfig) => call<KiConfig>("ki_config_set", { config }),
  kiTokenStatus: () => call<KiTokenStatus>("ki_token_status"),
  kiTokenSet: (token: string) => call<KiTokenStatus>("ki_token_set", { token }),
  kiTokenDelete: () => call<KiTokenStatus>("ki_token_delete"),
  kiModels: () => call<string[]>("ki_models"),
  /** Streamt die Antwort über `onDelta`; das Promise endet, wenn sie vollständig ist. */
  kiChat: (messages: KiChatMessage[], context: KiChatContext | null, onDelta: (text: string) => void) => {
    const channel = new Channel<string>();
    channel.onmessage = onDelta;
    return call<void>("ki_chat", { messages, context, onDelta: channel });
  },
  kiCancel: () => call<void>("ki_cancel"),
  openManual: () => call<void>("open_manual"),
  log: (level: "error" | "warn" | "info", message: string) =>
    call<void>("log_message", { level, message }),
  uiSchema: () => call<UiSchema>("ui_schema"),
  settingsGet: () => call<AppSettings>("settings_get"),
  settingsSet: (settings: AppSettings) => call<AppSettings>("settings_set", { settings }),

  projectState: () => call<ProjectState>("project_state"),
  projectRestoreLast: () => call<Snapshot | null>("project_restore_last"),
  projectNew: (name: string) => call<Snapshot | null>("project_new", { name }),
  projectOpen: () => call<Snapshot | null>("project_open"),
  projectOpenRecent: (path: string) => call<Snapshot | null>("project_open_recent", { path }),
  projectForgetRecent: (path: string) => call<RecentProject[]>("project_forget_recent", { path }),
  projectImport: () => call<ImportReport | null>("project_import"),
  projectImportTex: () => call<ImportReport | null>("project_import_tex"),
  projectSave: () => call<Snapshot>("project_save"),
  projectSaveAs: (name: string) => call<Snapshot | null>("project_save_as", { name }),
  projectClose: () => call<boolean>("project_close"),
  projectExportLegacy: (format: "xml" | "json") =>
    call<string | null>("project_export_legacy", { format }),
  appQuit: () => call<boolean>("app_quit"),

  outlineAddRoot: (a: Sel) => call<OutlineUpdate>("outline_add_root", a),
  outlineAddSibling: (a: Sel) => call<OutlineUpdate>("outline_add_sibling", a),
  outlineAddChild: (a: Sel) => call<OutlineUpdate>("outline_add_child", a),
  outlineDelete: (a: Sel) => call<OutlineUpdate>("outline_delete", a),
  outlinePromote: (a: Sel) => call<OutlineUpdate>("outline_promote", a),
  outlineDemote: (a: Sel) => call<OutlineUpdate>("outline_demote", a),
  outlineMove: (nodes: NodeId[], target: NodeId, index: number | null) =>
    call<OutlineUpdate>("outline_move", { nodes, target, index }),
  outlineAbilities: (a: Sel) => call<Abilities>("outline_abilities", a),
  outlineCopy: (a: Sel) => call<boolean>("outline_copy", a),
  outlineCut: (a: Sel) => call<OutlineUpdate | null>("outline_cut", a),
  outlinePaste: (a: Sel) => call<OutlineUpdate | null>("outline_paste", a),
  outlineSearch: (query: string) => call<SearchResult>("outline_search", { query }),
  historyUndo: () => call<OutlineUpdate>("history_undo"),
  historyRedo: () => call<OutlineUpdate>("history_redo"),
  nodeSetTitle: (id: NodeId, title: string) => call<Snapshot>("node_set_title", { id, title }),
  nodeSetContent: (id: NodeId, content: string) => call<boolean>("node_set_content", { id, content }),
  documentSetTitle: (title: string) => call<Snapshot>("document_set_title", { title }),
  columnAdd: (title: string, columnType: ColumnType) =>
    call<Snapshot>("column_add", { title, columnType }),
  columnRename: (id: ColumnId, title: string) => call<Snapshot>("column_rename", { id, title }),
  columnRemove: (id: ColumnId) => call<Snapshot>("column_remove", { id }),
  columnSetValue: (column: ColumnId, node: NodeId, value: ColumnValue) =>
    call<boolean>("column_set_value", { column, node, value }),
  completionItems: () => call<CompletionItems>("completion_items"),

  formalitiesGet: () => call<LatexSettings>("formalities_get"),
  formalitiesSet: (settings: LatexSettings) => call<LatexSettings>("formalities_set", { settings }),
  sourcesGet: () => call<SourcesState>("sources_get"),
  sourcesApply: (action: SourcesAction, today: string) =>
    call<SourcesState>("sources_apply", { action, today }),
  sourcesCopyBib: () => call<void>("sources_copy_bib"),
  sourcesSaveBib: () => call<string | null>("sources_save_bib"),
  sourcesImportBibCheck: () => call<BibImportPreview | null>("sources_import_bib_check"),
  sourcesImportBibApply: () =>
    call<{ state: SourcesState; added: number }>("sources_import_bib_apply"),
  imagesRefresh: () => call<ImagesState>("images_refresh"),
  imagesImportDialog: () => call<ImportedImages | null>("images_import_dialog"),
  imagesImportDropped: () => call<ImportedImages | null>("images_import_dropped"),
  imageUpdate: (update: ImageUpdate) =>
    call<{ state: ImagesState; labelError: string | null }>("image_update", { update }),
  imageSuggestLabel: (fileName: string) => call<string>("image_suggest_label", { fileName }),
  imageRename: (fileName: string, newBase: string) =>
    call<[ImagesState, string]>("image_rename", { fileName, newBase }),
  imageDelete: (fileName: string) => call<ImagesState | null>("image_delete", { fileName }),
  imageThumbnail: (fileName: string, max: number) => bytes("image_thumbnail", { fileName, max }),
  imageCopyLatex: (fileName: string) => call<void>("image_copy_latex", { fileName }),
  imagesOpenFolder: () => call<void>("images_open_folder"),
  copyText: (text: string) => call<void>("copy_text", { text }),

  buildStart: () => call<BuildReport>("build_start"),
  buildCancel: () => call<void>("build_cancel"),
  previewPdf: () => bytes("preview_pdf"),
  synctexEdit: (page: number, x: number, y: number) =>
    call<SourcePosition | null>("synctex_edit", { page, x, y }),
  synctexView: (node: NodeId, line: number | null) =>
    call<PdfLocation | null>("synctex_view", { node, line }),
  exportTex: () => call<string | null>("export_tex"),
  exportPdf: () => call<{ report: BuildReport; saved: string | null } | null>("export_pdf"),
  texStatus: () => call<TexStatus>("tex_status"),
  texRedetect: () => call<TexStatus>("tex_redetect"),
  texChooseDirectory: (reset: boolean) => call<TexStatus | null>("tex_choose_directory", { reset }),
};

/** Menü-IDs aus `src-tauri/src/menu.rs`. */
export type MenuId = string;

export function onMenu(handler: (id: MenuId) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => {});
  return listen<string>("menu", (event) => handler(event.payload));
}

export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => {});
  return listen<T>(name, (event) => handler(event.payload));
}
