import { useEffect, useRef } from "react";
import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";
import { useBuild } from "../state/build";
import { useView } from "../state/view";

/** „Build-Fehler“ (Java: `BuildAction.showBuildErrors`): die ersten 5 Fehler und das Log-Ende. */
export function BuildErrorDialog() {
  const report = useBuild((s) => s.failed);
  const setFailed = useBuild((s) => s.setFailed);
  const log = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const el = log.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [report]);
  if (!report) return null;
  const close = () => setFailed(null);
  return (
    <Dialog open title="Build-Fehler" onClose={close} width={760}
      footer={<>
        {report.noTex && (
          <Button onClick={() => {
            close();
            useView.getState().setSettingsOpen(true, "latex");
          }}>LaTeX einrichten…</Button>
        )}
        <Button variant="primary" onClick={close}>OK</Button>
      </>}>
      <div className="mb-2">
        <p className="font-semibold">Kompilierung fehlgeschlagen.</p>
        {report.errors.slice(0, 5).map((e, i) => <p key={i} className="select-text">{e}</p>)}
      </div>
      {report.log !== "" && (
        <textarea
          ref={log}
          readOnly
          value={report.log}
          rows={22}
          className="w-full resize-none rounded-md border border-line bg-surface-2 p-2 font-mono text-[12px]
            leading-snug outline-none"
        />
      )}
    </Dialog>
  );
}
