import { useEffect, useState } from "react";
import { CheckCircle2, RefreshCw, XCircle } from "lucide-react";
import { Button } from "../components/Button";
import { inTauri, ipc, type TexStatus, type ToolStatus } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { isMac } from "../lib/platform";

function Tool({ name, tool, optional }: { name: string; tool: ToolStatus; optional?: boolean }) {
  return (
    <li className="flex items-start gap-2 py-1">
      {tool.works
        ? <CheckCircle2 size={15} className="mt-0.5 shrink-0 text-[#1a7f37]" />
        : <XCircle size={15} className={`mt-0.5 shrink-0 ${optional ? "text-faint" : "text-danger"}`} />}
      <span className="min-w-0">
        <span className="font-medium">{name}</span>
        {optional && !tool.works && <span className="text-muted"> (optional)</span>}
        <span className="block truncate text-[11.5px] text-muted select-text" title={tool.path ?? ""}>
          {tool.path ?? "nicht gefunden"}{tool.info ? ` · ${tool.info}` : ""}
        </span>
      </span>
    </li>
  );
}

/** LaTeX-Installation finden und prüfen (ADR-002). */
export function LatexTab() {
  const [status, setStatus] = useState<TexStatus | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async (fn: () => Promise<TexStatus | null>) => {
    setBusy(true);
    try {
      const s = await fn();
      if (s) setStatus(s);
    } catch (error) {
      reportError(error);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (inTauri()) void run(ipc.texStatus);
  }, []);

  const inst = status?.installation;
  const ready = inst ? inst.latexmk.works && inst.pdflatex.works : false;

  return (
    <div className="flex flex-col gap-3">
      <section>
        <h3 className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">Installation</h3>
        {!inst ? (
          <p className="text-muted">{busy ? "Suche LaTeX …" : "Noch nicht geprüft."}</p>
        ) : (
          <>
            <p className={ready ? "" : "text-danger"}>
              {ready ? `Gefunden: ${inst.distribution}` : "Keine vollständige LaTeX-Installation gefunden."}
              {inst.directory && <span className="block text-[11.5px] text-muted select-text">{inst.directory} ({inst.source})</span>}
            </p>
            <ul className="mt-1">
              <Tool name="latexmk" tool={inst.latexmk} />
              <Tool name="pdflatex" tool={inst.pdflatex} />
              <Tool name="bibtex" tool={inst.bibtex} optional />
              <Tool name="biber" tool={inst.biber} optional />
            </ul>
          </>
        )}
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button icon={<RefreshCw size={13} />} disabled={busy} onClick={() => void run(ipc.texRedetect)}>
            Erneut suchen
          </Button>
          <Button disabled={busy} onClick={() => void run(() => ipc.texChooseDirectory(false))}>
            Ordner mit pdflatex wählen…
          </Button>
          {status?.userDirectory && (
            <Button disabled={busy} onClick={() => void run(() => ipc.texChooseDirectory(true))}>
              Automatisch suchen
            </Button>
          )}
        </div>
      </section>
      {!ready && (
        <section className="rounded-md bg-surface-2 p-3 text-[12.5px] ring-1 ring-line">
          <h3 className="mb-1 font-semibold">LaTeX installieren</h3>
          {isMac() ? (
            <p>MacTeX von <span className="select-text">https://tug.org/mactex/</span> installieren und TeXlinr
              danach neu starten. Programme unter <code>/Library/TeX/texbin</code> werden automatisch gefunden.</p>
          ) : (
            <p>MiKTeX von <span className="select-text">https://miktex.org/download</span> oder TeX Live von{" "}
              <span className="select-text">https://tug.org/texlive/</span> installieren. MiKTeX braucht zusätzlich
              Perl für latexmk (z. B. Strawberry Perl).</p>
          )}
        </section>
      )}
    </div>
  );
}
