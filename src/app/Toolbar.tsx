import {
  ChevronsDownUp, ChevronsUpDown, Columns3, Hammer, IndentDecrease, IndentIncrease,
  ListPlus, PanelRight, Plus, SquarePlus, Trash2,
} from "lucide-react";
import { IconButton } from "../components/IconButton";
import { formatShortcut } from "../lib/platform";
import { useView } from "../state/view";

const PHASE_D = "Wird mit der Gliederung migriert";

/**
 * Werkzeugleiste (ersetzt `view.Toolbar`). Die Gliederungsaktionen und der Build werden in
 * Phase D angeschlossen und sind bis dahin deaktiviert.
 */
export function Toolbar() {
  const { previewVisible, togglePreview } = useView();
  const s = (a: string) => formatShortcut(a);
  return (
    <header className="flex h-11 shrink-0 items-center gap-0.5 border-b border-line bg-surface px-2">
      <IconButton label="Root-Eintrag" shortcut={s("CmdOrCtrl+Shift+R")} disabled title={PHASE_D} showLabel>
        <SquarePlus size={16} />
      </IconButton>
      <IconButton label="Eintrag" shortcut={s("CmdOrCtrl+W")} disabled title={PHASE_D} showLabel>
        <Plus size={16} />
      </IconButton>
      <IconButton label="Untereintrag" shortcut={s("CmdOrCtrl+Shift+Enter")} disabled title={PHASE_D} showLabel>
        <ListPlus size={16} />
      </IconButton>
      <IconButton label="Löschen" disabled title={PHASE_D}>
        <Trash2 size={16} />
      </IconButton>
      <div className="mx-1 h-5 w-px bg-line" />
      <IconButton label="Ausrücken" shortcut={s("CmdOrCtrl+Left")} disabled title={PHASE_D}>
        <IndentDecrease size={16} />
      </IconButton>
      <IconButton label="Einrücken" shortcut={s("CmdOrCtrl+Right")} disabled title={PHASE_D}>
        <IndentIncrease size={16} />
      </IconButton>
      <IconButton label="Aufklappen" disabled title={PHASE_D}>
        <ChevronsUpDown size={16} />
      </IconButton>
      <IconButton label="Zuklappen" disabled title={PHASE_D}>
        <ChevronsDownUp size={16} />
      </IconButton>
      <IconButton label="Neue Spalte" shortcut={s("CmdOrCtrl+Shift+N")} disabled title={PHASE_D}>
        <Columns3 size={16} />
      </IconButton>
      <div className="flex-1" />
      <IconButton label="PDF-Vorschau" onClick={togglePreview} aria-pressed={previewVisible}
        className={previewVisible ? "text-accent" : ""}>
        <PanelRight size={16} />
      </IconButton>
      <IconButton label="Build" shortcut="F5" disabled title="Wird mit der PDF-Erzeugung migriert" showLabel
        className="ml-1 border border-line-strong">
        <Hammer size={16} />
      </IconButton>
    </header>
  );
}
