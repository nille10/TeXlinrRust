import { FileInput, FolderOpen, FolderPlus } from "lucide-react";
import logo from "./logo.png";
import { Button } from "../components/Button";

/**
 * Wird gezeigt, solange kein Projekt geöffnet ist (ADR-004). Neues Projekt, Öffnen und
 * Importieren werden in Phase D mit dem Projektformat (ADR-001) angeschlossen.
 */
export function StartScreen() {
  return (
    <div className="flex flex-1 items-center justify-center overflow-auto p-8">
      <div className="flex max-w-md flex-col items-center gap-5 text-center">
        <img src={logo} alt="" className="h-24 w-24 rounded-2xl drop-shadow-sm dark:bg-white/90 dark:p-2" draggable={false} />
        <div>
          <h1 className="text-[22px] font-semibold tracking-tight">TeXlinr</h1>
          <p className="mt-1 text-muted">Outliner für wissenschaftliche Arbeiten mit LaTeX und PDF-Vorschau</p>
        </div>
        <div className="flex flex-col gap-2 self-stretch">
          <Button variant="primary" icon={<FolderPlus size={15} />} disabled className="h-8 justify-center">
            Neues Projekt…
          </Button>
          <Button icon={<FolderOpen size={15} />} disabled className="h-8 justify-center">
            Projekt öffnen…
          </Button>
          <Button icon={<FileInput size={15} />} disabled className="h-8 justify-center">
            Aus TeXlinr 1.x importieren (XML/JSON)…
          </Button>
        </div>
        <p className="text-[12px] text-faint">
          Projekte anlegen, öffnen und importieren folgt im nächsten Migrationsschritt.
        </p>
      </div>
    </div>
  );
}
