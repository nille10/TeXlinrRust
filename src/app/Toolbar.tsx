import {
  ChevronsDownUp, ChevronsUpDown, Columns3, Hammer, IndentDecrease, IndentIncrease,
  ListPlus, Loader2, LocateFixed, PanelRight, Plus, SquarePlus, Trash2,
} from "lucide-react";
import { IconButton } from "../components/IconButton";
import { formatShortcut } from "../lib/platform";
import { editorFocused } from "../editor/editorBridge";
import { useBuild } from "../state/build";
import { useProject } from "../state/project";
import { useView } from "../state/view";
import * as A from "./actions";

/** Werkzeugleiste (ersetzt `view.Toolbar`). */
export function Toolbar() {
  const { previewVisible, togglePreview } = useView();
  const hasProject = useProject((s) => s.snapshot !== null);
  const hasSelection = useProject((s) => s.selection.length > 0);
  const abilities = useProject((s) => s.abilities);
  const running = useBuild((s) => s.running);
  const hasPdf = useBuild((s) => s.pdfVersion > 0);
  const s = (a: string) => formatShortcut(a);
  const off = !hasProject;
  return (
    <header className="flex h-11 shrink-0 items-center gap-0.5 border-b border-line bg-surface px-2">
      <IconButton label="Root-Eintrag" shortcut={s("Ctrl+Shift+R")} disabled={off} showLabel
        onClick={() => void A.addRoot()}>
        <SquarePlus size={16} />
      </IconButton>
      <IconButton label="Eintrag" shortcut={s("Ctrl+W")} disabled={off} showLabel
        onClick={() => void A.addSibling()}>
        <Plus size={16} />
      </IconButton>
      <IconButton label="Untereintrag" shortcut={s("Ctrl+Shift+Enter")} disabled={off || !abilities.addChild}
        showLabel onClick={() => void A.addChild()}>
        <ListPlus size={16} />
      </IconButton>
      <IconButton label="Löschen" disabled={off || !hasSelection}
        onClick={() => void A.deleteEntries()}>
        <Trash2 size={16} />
      </IconButton>
      <div className="mx-1 h-5 w-px bg-line" />
      <IconButton label="Ausrücken" shortcut={s("CmdOrCtrl+Left")} disabled={off || !abilities.promote}
        onClick={() => void A.promote()}>
        <IndentDecrease size={16} />
      </IconButton>
      <IconButton label="Einrücken" shortcut={s("CmdOrCtrl+Right")} disabled={off || !abilities.demote}
        onClick={() => void A.demote()}>
        <IndentIncrease size={16} />
      </IconButton>
      <IconButton label="Aufklappen" disabled={off} onClick={A.expandAll}>
        <ChevronsUpDown size={16} />
      </IconButton>
      <IconButton label="Zuklappen" disabled={off} onClick={A.collapseAll}>
        <ChevronsDownUp size={16} />
      </IconButton>
      <IconButton label="Neue Spalte" shortcut={s("CmdOrCtrl+Shift+N")} disabled={off} onClick={A.addColumn}>
        <Columns3 size={16} />
      </IconButton>
      <div className="flex-1" />
      {/* Wie Strg/⌘+J: aus dem Notizfeld die Cursorzeile, sonst die Überschrift. Der Knopf nimmt
          dem Editor den Fokus nicht, damit die Cursorzeile zählt. */}
      <IconButton label="Im PDF zeigen" shortcut={s("CmdOrCtrl+J")} disabled={off || !hasSelection || !hasPdf}
        onMouseDown={(e) => e.preventDefault()} onClick={() => void A.showInPdf(editorFocused())}>
        <LocateFixed size={16} />
      </IconButton>
      <IconButton label="PDF-Vorschau" onClick={togglePreview} aria-pressed={previewVisible}
        className={previewVisible ? "text-accent" : ""}>
        <PanelRight size={16} />
      </IconButton>
      <IconButton label="Build" shortcut="F5" disabled={off || running} showLabel
        onClick={() => void A.build()} className="ml-1 border border-line-strong">
        {running ? <Loader2 size={16} className="animate-spin" /> : <Hammer size={16} />}
      </IconButton>
    </header>
  );
}
