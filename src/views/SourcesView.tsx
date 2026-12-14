import { useEffect, useRef, useState } from "react";
import {
  ipc, type BibImportPreview, type SourceEdit, type SourcesAction, type SourcesState, type SourceEntry,
} from "../lib/ipc";
import { reportError } from "../lib/errors";
import { confirmWarning, today } from "../lib/confirm";
import { Button } from "../components/Button";
import { useProject } from "../state/project";
import { useSchema } from "../state/schema";
import { useToasts } from "../state/toast";
import { BibImportDialog } from "./BibImportDialog";

/** Text einer Listenzeile wie in `SourcePanel` (⚠ bei fehlenden Pflichtfeldern). */
export function rowText(entry: SourceEntry, missing: number): string {
  const title = (entry.values.TITLE ?? "").trim();
  let text = entry.key === "" ? "(ohne Schlüssel)" : entry.key;
  if (title !== "") text += "  ·  " + title;
  return missing > 0 ? "⚠ " + text : text;
}

/** Lokal vorwegnehmen, damit getippter Text nicht springt; Rust liefert danach den echten Stand. */
function applyLocally(entry: SourceEntry, change: SourceEdit): SourceEntry {
  switch (change.op) {
    case "setType": return { ...entry, type: change.type };
    case "setKey": return { ...entry, key: change.key };
    case "setField": return { ...entry, values: { ...entry.values, [change.field]: change.value } };
    case "setCorporateAuthor": return { ...entry, corporateAuthor: change.value };
    case "regenerateKey": return entry;
  }
}

const field = "w-full rounded-md border border-line-strong bg-surface px-2 outline-none focus:border-accent";

/** Literaturquellen (ersetzt `SourcePanel`). */
export function SourcesView() {
  const schema = useSchema((s) => s.schema);
  const [state, setState] = useState<SourcesState | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [bibPreview, setBibPreview] = useState<BibImportPreview | null>(null);
  const pending = useRef(0);
  const focusFirst = useRef(false);
  const form = useRef<HTMLDivElement>(null);

  const accept = (next: SourcesState) => {
    setState(next);
    setSelected(next.selected);
    if (next.dirty) useProject.getState().markDirty(true);
  };

  useEffect(() => {
    void (async () => {
      try {
        accept(await ipc.sourcesGet());
      } catch (error) {
        reportError(error);
      }
    })();
  }, []);

  // Neue Quelle: gleich ins erste Feld (Autor, sonst Titel).
  useEffect(() => {
    if (!focusFirst.current) return;
    focusFirst.current = false;
    form.current?.querySelector<HTMLElement>("[data-first]")?.focus();
  }, [state]);

  const run = async (action: SourcesAction) => {
    pending.current++;
    try {
      const next = await ipc.sourcesApply(action, today());
      pending.current--;
      if (pending.current === 0) accept(next);
    } catch (error) {
      pending.current--;
      reportError(error);
    }
  };

  const edit = (change: SourceEdit) => {
    if (!state || selected === null) return;
    const rows = state.rows.map((r, i) => (i === selected ? { ...r, entry: applyLocally(r.entry, change) } : r));
    setState({ ...state, rows });
    void run({ action: "edit", index: selected, change });
  };

  const remove = async () => {
    if (!state || selected === null) return;
    const key = state.rows[selected].entry.key;
    const name = key.trim() === "" ? "diese Quelle" : `„${key}“`;
    if (!(await confirmWarning(`${name} wirklich löschen?`, "Quelle löschen"))) return;
    void run({ action: "delete", index: selected });
  };

  const checkBib = async () => {
    try {
      const preview = await ipc.sourcesImportBibCheck();
      if (preview) setBibPreview(preview);
    } catch (error) {
      reportError(error, "Import fehlgeschlagen");
    }
  };

  const applyBib = async () => {
    const fileName = bibPreview?.fileName ?? "";
    setBibPreview(null);
    try {
      const result = await ipc.sourcesImportBibApply();
      accept(result.state);
      const n = result.added;
      useToasts.getState().push("info", n === 1
        ? `1 Quelle aus „${fileName}“ hinzugefügt.`
        : `${n} Quellen aus „${fileName}“ hinzugefügt.`);
    } catch (error) {
      reportError(error, "Import fehlgeschlagen");
    }
  };

  if (!state || !schema) return null;
  const row = selected !== null ? state.rows[selected] : undefined;
  const entry = row?.entry;
  const type = entry ? schema.sourceTypes.find((t) => t.name === entry.type) : undefined;
  const firstField = type?.fields.includes("AUTHOR") ? "AUTHOR" : "TITLE";

  return (
    <div className="flex min-h-0 flex-1 flex-col px-[18px] pt-4 pb-4">
      <h2 className="pb-2.5 text-[18px] font-semibold">Quellen</h2>
      <div className="flex min-h-0 flex-1 gap-3">
        {/* Liste */}
        <div className="flex w-[250px] shrink-0 flex-col gap-2">
          <ul role="listbox" aria-label="Quellen" tabIndex={0}
            onKeyDown={(e) => {
              if (state.rows.length === 0) return;
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const d = e.key === "ArrowDown" ? 1 : -1;
                setSelected((s) => Math.max(0, Math.min(state.rows.length - 1, (s ?? -1) + d)));
              }
            }}
            className="min-h-0 flex-1 overflow-auto rounded-md bg-surface ring-1 ring-line outline-none focus:ring-accent">
            {state.rows.map((r, i) => (
              <li key={i} role="option" aria-selected={i === selected}
                title={schema.sourceTypes.find((t) => t.name === r.entry.type)?.label}
                onMouseDown={() => setSelected(i)}
                className={`cursor-default truncate px-1.5 py-1
                  ${i === selected ? "bg-accent text-white" : "hover:bg-hover"}`}>
                {rowText(r.entry, r.issues.missing.length)}
              </li>
            ))}
          </ul>
          <Button className="justify-center" onClick={() => {
            focusFirst.current = true;
            void run({ action: "add", current: selected });
          }}>+ Neue Quelle</Button>
          <Button className="justify-center" title="Einträge einer .bib-Datei anhängen (vorhandene bleiben unverändert)"
            onClick={() => void checkBib()}>
            Aus .bib importieren …
          </Button>
          <div className="grid grid-cols-2 gap-1.5">
            <Button className="justify-center" disabled={selected === null}
              onClick={() => selected !== null && void run({ action: "duplicate", index: selected })}>
              Duplizieren
            </Button>
            <Button className="justify-center" disabled={selected === null} onClick={() => void remove()}>
              Löschen
            </Button>
          </div>
        </div>

        {/* Formular und Vorschau */}
        <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
          <div ref={form} className="min-h-0 flex-[7] overflow-auto">
            {!entry || !type ? (
              <div className="flex h-full items-center justify-center text-center text-faint">
                Noch keine Quelle gewählt.<br />Mit „+ Neue Quelle“ eine anlegen.
              </div>
            ) : (
              <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1.5 px-2 pb-1">
                <label htmlFor="s-type" className="text-right">Art der Quelle:</label>
                <select id="s-type" value={entry.type} onChange={(e) => edit({ op: "setType", type: e.target.value })}
                  className={`${field} h-7 max-w-[30ch]`}>
                  {schema.sourceTypes.map((t) => <option key={t.name} value={t.name}>{t.label}</option>)}
                </select>

                <label htmlFor="s-key" className="text-right">Zitierschlüssel:</label>
                <div className="flex max-w-[48ch] gap-1.5">
                  <input id="s-key" value={entry.key} onChange={(e) => edit({ op: "setKey", key: e.target.value })}
                    className={`${field} h-7 font-mono text-[12.5px]`} />
                  <Button title="Schlüssel neu aus Autor/Jahr bzw. Titel erzeugen"
                    onClick={() => edit({ op: "regenerateKey" })}>Neu erzeugen</Button>
                </div>
                <span />
                <span className="h-4 text-[11px] text-faint">
                  {entry.key === "" ? "" : `Im Text zitieren mit  \\cite:${entry.key}`}
                </span>

                {schema.sourceFields.filter((f) => type.fields.includes(f.name)).map((f) => {
                  const required = type.required.includes(f.name);
                  const id = `s-${f.name}`;
                  const value = entry.values[f.name] ?? "";
                  const common = {
                    id,
                    value,
                    title: f.tooltip ?? undefined,
                    "data-first": f.name === firstField ? true : undefined,
                  };
                  return [
                    <label key={`${f.name}-l`} htmlFor={id}
                      className={`text-right ${f.multiline ? "self-start pt-1" : ""}`}>
                      {f.label}{required ? " *" : ""}:
                    </label>,
                    f.multiline
                      ? <textarea key={f.name} {...common} rows={f.name === "AUTHOR" ? 3 : 2}
                        onChange={(e) => edit({ op: "setField", field: f.name, value: e.target.value })}
                        className={`${field} max-w-[48ch] py-1`} />
                      : <input key={f.name} {...common}
                        onChange={(e) => edit({ op: "setField", field: f.name, value: e.target.value })}
                        className={`${field} h-7 max-w-[48ch]`} />,
                    ...(f.name === "AUTHOR" ? [
                      <span key="corp-s" />,
                      <label key="corp" className="inline-flex items-center gap-2">
                        <input type="checkbox" checked={entry.corporateAuthor}
                          onChange={(e) => edit({ op: "setCorporateAuthor", value: e.target.checked })} />
                        Autor ist eine Organisation (z. B. Oracle Corporation)
                      </label>,
                    ] : []),
                  ];
                })}
                <span />
                <div className="min-h-4 text-[12px] text-danger">
                  {row.issues.problems.map((p) => <div key={p}>{p}</div>)}
                </div>
              </div>
            )}
          </div>

          <div className="flex min-h-0 flex-[3] flex-col gap-1.5 px-2">
            <div className="flex items-center justify-between gap-2">
              <span className="truncate font-semibold">Vorschau der .bib-Datei</span>
              <div className="flex gap-1.5">
                <Button onClick={() => void ipc.sourcesCopyBib().catch((e) => reportError(e))}>Kopieren</Button>
                <Button onClick={() => void ipc.sourcesSaveBib().catch((e) => reportError(e, "Speichern fehlgeschlagen"))}>
                  Als .bib speichern …
                </Button>
              </div>
            </div>
            <textarea readOnly aria-label="Vorschau der .bib-Datei" value={state.preview}
              className="min-h-0 flex-1 resize-none rounded-md border border-line bg-surface-2 p-2 font-mono text-[12px]
                outline-none [tab-size:2]" />
          </div>
        </div>
      </div>
      {bibPreview && (
        <BibImportDialog preview={bibPreview} onApply={() => void applyBib()} onClose={() => setBibPreview(null)} />
      )}
    </div>
  );
}
