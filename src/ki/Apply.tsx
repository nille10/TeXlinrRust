import { useState } from "react";
import { ArrowDownToLine, Check, Copy, Replace, TextCursorInput } from "lucide-react";
import { create } from "zustand";
import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";
import { applyKiEdit, editorView, kiTargetText, type KiTarget } from "../editor/editorBridge";
import { inTauri, ipc } from "../lib/ipc";
import { diffWords } from "./diff";
import { contextOfAnswer, useKi } from "./store";

export async function copyText(text: string) {
  if (inTauri()) await ipc.copyText(text);
  else await navigator.clipboard.writeText(text);
}

interface PendingReplace {
  title: string;
  before: string;
  after: string;
  target: KiTarget;
}

const useReplace = create<{ pending: PendingReplace | null; set: (p: PendingReplace | null) => void }>((set) => ({
  pending: null,
  set: (pending) => set({ pending }),
}));

const BTN = `inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-muted transition-colors
  hover:bg-hover hover:text-fg disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent`;

/**
 * Knöpfe zum Übernehmen einer Antwort ins Dokument. Jede Übernahme ist ein einzelner Schritt der
 * Editor-Historie (Strg+Z / Strg+Y).
 */
export function ApplyBar({ text, answerId, withCopy = false }: { text: string; answerId: number; withCopy?: boolean }) {
  const context = useKi((s) => contextOfAnswer(s.messages, answerId));
  const [problem, setProblem] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const run = (fn: () => string | null) => setProblem(fn());

  const replace = () => run(() => {
    if (!context) return null;
    const before = kiTargetText(context.target);
    if (before === null) return `Wähle den Eintrag „${context.title}“ wieder aus.`;
    useReplace.getState().set({ title: context.title, before, after: text, target: context.target });
    return null;
  });

  return (
    <div className="flex flex-col gap-0.5">
      <div className="flex flex-wrap items-center gap-0.5" role="group" aria-label="Antwort übernehmen">
        <button type="button" className={BTN} disabled={!context} onClick={replace}
          title={context
            ? `${context.selection ? "Markierung" : "Text"} in „${context.title}“ ersetzen (mit Vorschau)`
            : "Nur möglich, wenn die Frage einen Kontext hatte"}>
          <Replace size={12} /> Ersetzen
        </button>
        <button type="button" className={BTN}
          onClick={() => run(() => applyKiEdit("below", text, context?.target ?? null))}
          title={context ? `Unter ${context.selection ? "der Markierung" : "dem Text"} einfügen` : "Am Ende des Eintrags einfügen"}>
          <ArrowDownToLine size={12} /> Darunter einfügen
        </button>
        <button type="button" className={BTN} onClick={() => run(() => applyKiEdit("cursor", text, null))}
          title="An der Cursorposition im Editor einfügen">
          <TextCursorInput size={12} /> An Cursor einfügen
        </button>
        {withCopy && (
          <button type="button" className={BTN} onClick={() => void copyText(text).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          })}>
            {copied ? <Check size={12} /> : <Copy size={12} />} {copied ? "Kopiert" : "Kopieren"}
          </button>
        )}
      </div>
      {problem && <p role="alert" className="px-1.5 text-[11px] text-danger">{problem}</p>}
    </div>
  );
}

function DiffView({ before, after, side }: { before: string; after: string; side: "before" | "after" }) {
  const parts = diffWords(before, after);
  return (
    <div className="max-h-[50vh] min-h-24 overflow-auto rounded-lg border border-line bg-surface-2 p-2.5 font-mono
      text-[12px] leading-relaxed whitespace-pre-wrap break-words">
      {parts.map((p, i) => {
        if (p.kind === "same") return <span key={i}>{p.text}</span>;
        if (side === "before" && p.kind === "removed") {
          return <del key={i} className="rounded-sm bg-danger/15 text-danger decoration-danger/60">{p.text}</del>;
        }
        if (side === "after" && p.kind === "added") {
          return <ins key={i} className="rounded-sm bg-accent/15 text-accent no-underline">{p.text}</ins>;
        }
        return null;
      })}
    </div>
  );
}

/** Vorher-Nachher-Ansicht vor dem Ersetzen. */
export function ReplaceDialog() {
  const { pending, set } = useReplace();
  const [problem, setProblem] = useState<string | null>(null);
  const close = () => {
    setProblem(null);
    set(null);
  };
  const confirm = () => {
    if (!pending) return;
    const p = applyKiEdit("replace", pending.after, pending.target);
    if (p) {
      setProblem(p);
      return;
    }
    close();
    // Der Dialog gibt beim Schließen den Fokus an den Knopf zurück; Strg+Z soll aber im Editor wirken.
    setTimeout(() => editorView()?.focus(), 0);
  };
  return (
    <Dialog
      open={pending !== null}
      title={pending ? `Ersetzen in „${pending.title}“` : "Ersetzen"}
      onClose={close}
      width={860}
      footer={(
        <>
          {problem && <p role="alert" className="mr-auto self-center text-[12px] text-danger">{problem}</p>}
          <Button onClick={close}>Abbrechen</Button>
          <Button variant="primary" icon={<Replace size={14} />} onClick={confirm}>Ersetzen</Button>
        </>
      )}
    >
      {pending && (
        <div className="grid grid-cols-2 gap-3">
          <section className="flex min-w-0 flex-col gap-1.5">
            <h3 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Vorher</h3>
            <DiffView before={pending.before} after={pending.after} side="before" />
          </section>
          <section className="flex min-w-0 flex-col gap-1.5">
            <h3 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Nachher</h3>
            <DiffView before={pending.before} after={pending.after} side="after" />
          </section>
          <p className="col-span-2 text-[11.5px] text-muted">
            Strg+Z im Editor macht das Ersetzen in einem Schritt rückgängig, Strg+Y stellt es wieder her.
          </p>
        </div>
      )}
    </Dialog>
  );
}
