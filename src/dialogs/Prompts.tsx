import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";
import { useView, type Prompt } from "../state/view";
import * as A from "../app/actions";

/** Einzeilige Eingabe mit OK/Abbrechen (ersetzt `JOptionPane.showInputDialog`). */
export function InputDialog({ open, title, label, initial, okLabel = "OK", onOk, onClose, children }: {
  open: boolean;
  title: string;
  label: string;
  initial: string;
  okLabel?: string;
  onOk: (value: string) => void;
  onClose: () => void;
  children?: ReactNode;
}) {
  const [value, setValue] = useState(initial);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!open) return;
    setValue(initial);
    requestAnimationFrame(() => input.current?.select());
  }, [open, initial]);
  const submit = () => {
    if (value.trim() === "") return;
    onOk(value);
    onClose();
  };
  return (
    <Dialog open={open} title={title} onClose={onClose} width={420}
      footer={<>
        <Button onClick={onClose}>Abbrechen</Button>
        <Button variant="primary" disabled={value.trim() === ""} onClick={submit}>{okLabel}</Button>
      </>}>
      <label className="flex flex-col gap-1.5">
        <span className="whitespace-pre-line">{label}</span>
        <input
          ref={input}
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              submit();
            }
          }}
          className="h-7 rounded-md border border-line-strong bg-surface px-2 outline-none focus:border-accent"
        />
      </label>
      {children}
    </Dialog>
  );
}

/** „Neue Spalte“ mit Titel und Typ (Java: `AddColumnAction`). */
function AddColumnDialog({ onClose }: { onClose: () => void }) {
  const [title, setTitle] = useState("Neue Spalte");
  const [type, setType] = useState<"CHECKBOX" | "TEXTFIELD">("CHECKBOX");
  const submit = () => {
    void A.createColumn(title, type);
    onClose();
  };
  return (
    <Dialog open title="Neue Spalte" onClose={onClose} width={380}
      footer={<>
        <Button onClick={onClose}>Abbrechen</Button>
        <Button variant="primary" onClick={submit}>OK</Button>
      </>}>
      <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-2.5">
        <label htmlFor="col-title">Titel:</label>
        <input id="col-title" autoFocus value={title} maxLength={20} onChange={(e) => setTitle(e.target.value)}
          onFocus={(e) => e.target.select()}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              submit();
            }
          }}
          className="h-7 rounded-md border border-line-strong bg-surface px-2 outline-none focus:border-accent" />
        <label htmlFor="col-type">Typ:</label>
        <select id="col-type" value={type} onChange={(e) => setType(e.target.value as typeof type)}
          className="h-7 rounded-md border border-line-strong bg-surface px-1.5">
          <option value="CHECKBOX">Checkbox</option>
          <option value="TEXTFIELD">Textfeld</option>
        </select>
      </div>
    </Dialog>
  );
}

function ImportReportDialog({ prompt, onClose }: {
  prompt: Extract<Prompt, { kind: "importReport" }>;
  onClose: () => void;
}) {
  return (
    <Dialog open title="Import abgeschlossen" onClose={onClose} width={520}
      footer={<Button variant="primary" onClick={onClose}>OK</Button>}>
      {prompt.copiedImages.length > 0 && (
        <section className="mb-3">
          <h3 className="mb-1 font-semibold">In den Projektordner kopierte Bilder ({prompt.copiedImages.length})</h3>
          <ul className="max-h-40 overflow-auto rounded-md bg-surface-2 p-2 font-mono text-[12px] ring-1 ring-line">
            {prompt.copiedImages.map((name) => <li key={name}>{name}</li>)}
          </ul>
        </section>
      )}
      {prompt.warnings.length > 0 && (
        <section>
          <h3 className="mb-1 font-semibold">Hinweise</h3>
          <ul className="max-h-48 list-disc overflow-auto pl-5 text-[12.5px]">
            {prompt.warnings.map((w, i) => <li key={i}>{w}</li>)}
          </ul>
        </section>
      )}
    </Dialog>
  );
}

/** Zeigt den gerade angeforderten Eingabedialog. */
export function Prompts() {
  const prompt = useView((s) => s.prompt);
  const setPrompt = useView((s) => s.setPrompt);
  const close = () => setPrompt(null);
  if (!prompt) return null;
  switch (prompt.kind) {
    case "newProject":
      return <InputDialog open title="Neues Projekt" label="Name des Projekts:" initial="Neues Projekt"
        okLabel="Weiter…" onOk={(name) => void A.createProject(name.trim())} onClose={close}>
        <p className="mt-2 text-[12px] text-muted">Danach wählst du den Ordner, in dem der Projektordner angelegt wird.</p>
      </InputDialog>;
    case "saveAs":
      return <InputDialog open title="Speichern unter" label="Name der Kopie:" initial={prompt.suggestion}
        okLabel="Weiter…" onOk={(name) => void A.saveProjectAsNamed(name.trim())} onClose={close}>
        <p className="mt-2 text-[12px] text-muted">Danach wählst du den Ordner für die Kopie (mit allen Bildern).</p>
      </InputDialog>;
    case "addColumn":
      return <AddColumnDialog onClose={close} />;
    case "importReport":
      return <ImportReportDialog prompt={prompt} onClose={close} />;
  }
}
