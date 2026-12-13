import { FileCode, FileInput, FolderClosed, FolderOpen, FolderPlus, X } from "lucide-react";
import logo from "./logo.png";
import { Button } from "../components/Button";
import { ipc } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { useProject } from "../state/project";
import * as A from "./actions";

/** Wird gezeigt, solange kein Projekt geöffnet ist (ADR-004). */
export function StartScreen() {
  const recent = useProject((s) => s.recent);
  const forget = async (path: string) => {
    try {
      useProject.getState().setRecent(await ipc.projectForgetRecent(path));
    } catch (error) {
      reportError(error);
    }
  };
  return (
    <div className="flex flex-1 items-center justify-center overflow-auto p-8">
      <div className="flex w-full max-w-md flex-col items-center gap-5 text-center">
        <img src={logo} alt="" className="h-24 w-24 rounded-2xl drop-shadow-sm dark:bg-white/90 dark:p-2" draggable={false} />
        <div>
          <h1 className="text-[22px] font-semibold tracking-tight">TeXlinr</h1>
          <p className="mt-1 text-muted">Outliner für wissenschaftliche Arbeiten mit LaTeX und PDF-Vorschau</p>
        </div>
        <div className="flex flex-col gap-2 self-stretch">
          <Button variant="primary" icon={<FolderPlus size={15} />} className="h-8 justify-center"
            onClick={A.newProject}>
            Neues Projekt…
          </Button>
          <Button icon={<FolderOpen size={15} />} className="h-8 justify-center" onClick={() => void A.openProject()}>
            Projekt öffnen…
          </Button>
          <Button icon={<FileInput size={15} />} className="h-8 justify-center" onClick={() => void A.importLegacy()}>
            Aus TeXlinr 1.x importieren (XML/JSON)…
          </Button>
          <Button icon={<FileCode size={15} />} className="h-8 justify-center" onClick={() => void A.importTex()}>
            LaTeX-Datei importieren (.tex)…
          </Button>
        </div>
        {recent.length > 0 && (
          <section className="self-stretch text-left">
            <h2 className="mb-1.5 text-[11px] font-semibold tracking-wide text-muted uppercase">Zuletzt geöffnet</h2>
            <ul className="overflow-hidden rounded-lg bg-surface-2 ring-1 ring-line">
              {recent.map((r) => (
                <li key={r.path} className="group flex items-center border-b border-line last:border-b-0">
                  <button type="button" disabled={!r.exists} title={r.exists ? r.path : `Nicht gefunden: ${r.path}`}
                    onClick={() => void A.openRecent(r.path)}
                    className="flex min-w-0 flex-1 items-center gap-2 px-3 py-2 text-left hover:bg-hover
                      disabled:cursor-not-allowed disabled:opacity-50">
                    <FolderClosed size={15} className="shrink-0 text-muted" />
                    <span className="min-w-0">
                      <span className="block truncate font-medium">{r.name}</span>
                      <span className="block truncate text-[11px] text-muted">{r.path}</span>
                    </span>
                  </button>
                  <button type="button" aria-label={`${r.name} aus der Liste entfernen`} title="Aus der Liste entfernen"
                    onClick={() => void forget(r.path)}
                    className="mr-1.5 rounded p-1 text-faint opacity-0 hover:bg-hover hover:text-fg
                      group-hover:opacity-100 focus:opacity-100">
                    <X size={14} />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </div>
  );
}
