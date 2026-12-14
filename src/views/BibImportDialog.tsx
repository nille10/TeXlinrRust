import type { ReactNode } from "react";
import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";
import type { BibImportPreview, BibIssue } from "../lib/ipc";

/** Kopfzeile des Prüfberichts. */
export function bibSummary(p: BibImportPreview): string {
  const n = p.added.length;
  const parts = [
    n === 0 ? "Keine neue Quelle" : n === 1 ? "1 neue Quelle" : `${n} neue Quellen`,
  ];
  if (p.skipped.length > 0) parts.push(`${p.skipped.length} übersprungen`);
  if (p.invalid.length > 0) parts.push(`${p.invalid.length} fehlerhaft`);
  return parts.join(" · ");
}

function addLabel(n: number): string {
  return n === 1 ? "1 Quelle hinzufügen" : `${n} Quellen hinzufügen`;
}

function Section({ title, count, tone, children }: {
  title: string;
  count: number;
  tone?: "danger";
  children: ReactNode;
}) {
  if (count === 0) return null;
  return (
    <section className="mb-3">
      <h3 className={`mb-1 font-semibold ${tone === "danger" ? "text-danger" : ""}`}>{title} ({count})</h3>
      {children}
    </section>
  );
}

function Issues({ items }: { items: BibIssue[] }) {
  return (
    <ul className="max-h-40 overflow-auto rounded-md bg-surface-2 p-2 text-[12.5px] ring-1 ring-line">
      {items.map((i, n) => (
        <li key={n} className="py-0.5">
          <span className="text-faint">Zeile {i.line}</span>
          {i.key !== "" && <span className="font-mono"> · {i.key}</span>}
          <span>: {i.message}</span>
        </li>
      ))}
    </ul>
  );
}

/** Prüfbericht vor dem Import; übernimmt erst nach „Hinzufügen“. */
export function BibImportDialog({ preview, onApply, onClose }: {
  preview: BibImportPreview;
  onApply: () => void;
  onClose: () => void;
}) {
  const n = preview.added.length;
  return (
    <Dialog open title={`„${preview.fileName}“ importieren`} onClose={onClose} width={620}
      footer={n > 0
        ? <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button variant="primary" onClick={onApply}>{addLabel(n)}</Button>
        </>
        : <Button variant="primary" onClick={onClose}>Schließen</Button>}>
      <p className="mb-1 font-semibold">{bibSummary(preview)}</p>
      <p className="mb-3 text-[12px] text-muted">
        Neue Quellen werden ans Ende der Liste angehängt. Vorhandene Quellen werden nicht verändert.
      </p>
      {preview.fileNotes.map((t) => <p key={t} className="mb-3 text-[12.5px]">{t}</p>)}
      <Section title="Werden hinzugefügt" count={n}>
        <ul className="max-h-40 overflow-auto rounded-md bg-surface-2 p-2 text-[12.5px] ring-1 ring-line">
          {preview.added.map((e) => (
            <li key={e.key} className="truncate py-0.5">
              <span className="font-mono">{e.key}</span>
              {e.title !== "" && <span>  ·  {e.title}</span>}
              <span className="text-faint">  ({e.typeLabel})</span>
            </li>
          ))}
        </ul>
      </Section>
      <Section title="Fehlerhaft, nicht übernommen" count={preview.invalid.length} tone="danger">
        <Issues items={preview.invalid} />
      </Section>
      <Section title="Übersprungen" count={preview.skipped.length}>
        <Issues items={preview.skipped} />
      </Section>
      <Section title="Hinweise" count={preview.notes.length}>
        <Issues items={preview.notes} />
      </Section>
    </Dialog>
  );
}
