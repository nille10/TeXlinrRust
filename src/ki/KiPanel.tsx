import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { MessageSquarePlus, Paperclip, SendHorizontal, Sparkles, Square, X } from "lucide-react";
import { useKiContext, MAX_CONTEXT_CHARS, type KiContext } from "./context";
import type { AppError } from "../lib/ipc";
import { useView } from "../state/view";
import { CodeBlock } from "./CodeBlock";
import { Formula } from "./Formula";
import { parseAnswer, splitDisplayMath, stripThinking } from "./parse";
import { ApplyBar, ReplaceDialog } from "./Apply";
import { QUICK_ACTIONS } from "./quickActions";
import { inTauri, ipc } from "../lib/ipc";
import { formatShortcut } from "../lib/platform";
import { useKi, type AttachedContext, type KiMessage } from "./store";

/** Fließtext; abgesetzte Formeln ($$ … $$, \[ … \]) erscheinen als Vorschau. */
function TextWithMath({ text, done }: { text: string; done: boolean }) {
  const parts = done ? splitDisplayMath(text) : [{ kind: "text" as const, text }];
  return (
    <div className="my-1 first:mt-0 last:mb-0">
      {parts.map((p, i) => p.kind === "text"
        ? <span key={i} className="whitespace-pre-wrap">{p.text}</span>
        : <div key={i} className="my-1 rounded-md bg-surface px-2 py-1 ring-1 ring-line"><Formula formula={p.formula} /></div>)}
    </div>
  );
}

function Answer({ message }: { message: KiMessage }) {
  const segments = parseAnswer(message.text);
  return (
    <>
      {segments.map((seg, i) => seg.kind === "text"
        ? <TextWithMath key={i} text={seg.text} done={!message.pending} />
        : <CodeBlock key={i} code={seg.code} lang={seg.lang} done={seg.closed || !message.pending} answerId={message.id} />)}
      {!message.pending && !message.error && segments.length > 0 && segments.every((s) => s.kind === "text") && (
        <div className="-mx-1.5 mt-1 border-t border-line pt-0.5">
          <ApplyBar text={stripThinking(message.text).trim()} answerId={message.id} withCopy />
        </div>
      )}
      {message.pending && (
        <span className="inline-block animate-pulse text-muted" aria-label="Antwort wird geschrieben">▍</span>
      )}
    </>
  );
}

function ErrorNote({ error }: { error: AppError }) {
  const needsSettings = ["no_token", "invalid_token", "not_found", "invalid_config", "keyring"].includes(error.code);
  return (
    <div role="alert" className="rounded-lg border border-danger/40 bg-danger/5 px-2.5 py-2 text-[12.5px]">
      <p className="text-fg">{error.message}</p>
      {needsSettings && (
        <button type="button" onClick={() => useView.getState().setSettingsOpen(true, "ki")}
          className="mt-1 text-[12px] font-medium text-accent hover:underline">
          Einstellungen öffnen
        </button>
      )}
    </div>
  );
}

function Bubble({ message }: { message: KiMessage }) {
  if (message.role === "user") {
    return (
      <div className="flex justify-end">
        <div className="max-w-[85%] rounded-2xl rounded-br-md bg-accent px-3 py-2 text-[13px] whitespace-pre-wrap
          text-white shadow-sm" data-role="user">
          {message.text}
          {message.context && (
            <span className="mt-1 flex items-center gap-1 text-[11px] text-white/75">
              <Paperclip size={11} /> {message.context.selection ? "Markierung aus" : "Kontext:"} {message.context.title}
            </span>
          )}
        </div>
      </div>
    );
  }
  return (
    <div className="flex items-start gap-2" data-role="assistant">
      <span className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-accent-light
        text-accent">
        <Sparkles size={13} />
      </span>
      <div className="min-w-0 max-w-[88%] flex-1 rounded-2xl rounded-tl-md border border-line bg-surface-2 px-3 py-2
        text-[13px] text-fg">
        {(message.text || message.pending) && <Answer message={message} />}
        {message.error && <ErrorNote error={message.error} />}
      </div>
    </div>
  );
}

/** Sichtbare Anzeige, welcher Text mit der nächsten Frage geht. */
function ContextBar({ context, off, setOff }: { context: KiContext; off: boolean; setOff: (off: boolean) => void }) {
  if (context.kind === "none") return null;
  const chip = "flex min-w-0 items-center gap-1.5 rounded-md px-2 py-1 text-[11.5px]";
  if (off) {
    return (
      <button type="button" onClick={() => setOff(false)}
        className={`${chip} mb-2 text-muted hover:bg-hover hover:text-fg`}>
        <Paperclip size={12} /> Kontext „{context.title}“ anfügen
      </button>
    );
  }
  if (context.kind === "empty") {
    return <p className={`${chip} mb-2 text-faint`}><Paperclip size={12} /> „{context.title}“ ist leer, kein Kontext</p>;
  }
  if (context.kind === "tooLong") {
    return (
      <p role="status" className={`${chip} mb-2 bg-danger/10 text-fg`}>
        <Paperclip size={12} className="shrink-0" />
        <span>
          „{context.title}“ ist zu lang ({context.length.toLocaleString("de-DE")} Zeichen, höchstens{" "}
          {MAX_CONTEXT_CHARS.toLocaleString("de-DE")}). Markiere den Teil, um den es geht.
        </span>
      </p>
    );
  }
  return (
    <div className="mb-2 flex min-w-0 items-center gap-2 rounded-lg bg-accent/10 py-1 pr-1 pl-2.5 text-[12px]
      text-fg ring-1 ring-accent/35" data-testid="ki-context">
      <Paperclip size={13} className="shrink-0 text-accent" />
      <span className="min-w-0 flex-1 truncate">
        <span className="text-muted">{context.kind === "selection" ? "Markierung:" : "Kontext:"}</span>{" "}
        <span className="font-medium">{context.title}</span>
      </span>
      {context.kind === "selection" && (
        <span className="shrink-0 rounded-full bg-accent px-2 py-0.5 text-[10.5px] font-medium text-white">
          {context.text.length.toLocaleString("de-DE")} Zeichen
        </span>
      )}
      <button type="button" onClick={() => setOff(true)} aria-label="Kontext nicht mitschicken"
        title="Kontext nicht mitschicken"
        className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-fg transition-colors
          hover:bg-accent/20">
        <X size={14} strokeWidth={2.25} />
      </button>
    </div>
  );
}

/** Chat-Panel als rechte Seitenleiste neben der PDF-Vorschau. */
export function KiPanel() {
  const { messages, busy, send, newChat, setOpen, stop, contextOff, setContextOff } = useKi();
  const context = useKiContext();
  const needsToken = useKi((s) => inTauri() && s.tokenLoaded && s.tokenMasked === null);
  const [draft, setDraft] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => {
    input.current?.focus();
  }, []);

  useEffect(() => {
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages]);

  const usable = !contextOff && (context.kind === "entry" || context.kind === "selection");

  /** Sichtbarer Kontext plus Quellen-Schlüssel des Projekts. */
  const attachContext = async (): Promise<AttachedContext | null> => {
    if (!usable || (context.kind !== "entry" && context.kind !== "selection")) return null;
    let citeKeys: string[] = [];
    if (inTauri()) {
      try {
        citeKeys = (await ipc.completionItems()).citations.map((c) => c.insert);
      } catch {
        citeKeys = [];
      }
    }
    const selection = context.kind === "selection";
    return {
      title: context.title,
      text: context.text,
      selection,
      citeKeys,
      target: selection
        ? { node: context.node, range: { from: context.from, to: context.to, text: context.text } }
        : { node: context.node },
    };
  };

  const quick = (prompt: string, label: string) => {
    if (busy || !usable) return;
    void attachContext().then((attach) => attach && send(prompt, attach, label));
  };

  const submit = () => {
    if (!draft.trim() || busy) return;
    void attachContext().then((attach) => send(draft, attach));
    setDraft("");
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      submit();
    }
  };

  return (
    <aside aria-label="KI-Assistent" className="flex w-[340px] shrink-0 flex-col border-l border-line bg-surface
      max-[1000px]:w-[280px]">
      <header className="flex h-10 shrink-0 items-center gap-2 border-b border-line px-3">
        <Sparkles size={15} className="text-accent" />
        <h2 className="flex-1 text-[13px] font-semibold">KI-Assistent</h2>
        <button type="button" onClick={newChat} title="Neuer Chat" aria-label="Neuer Chat"
          className="rounded-md p-1.5 text-muted hover:bg-hover hover:text-fg">
          <MessageSquarePlus size={15} />
        </button>
        <button type="button" onClick={() => setOpen(false)} aria-label="Schließen"
          title={`Schließen (${formatShortcut("CmdOrCtrl+K")})`}
          className="rounded-md p-1.5 text-muted hover:bg-hover hover:text-fg">
          <X size={15} />
        </button>
      </header>

      <div ref={list} role="log" aria-label="Nachrichten" className="flex min-h-0 flex-1 flex-col gap-3
        overflow-y-auto px-3 py-3">
        {messages.length === 0 ? (
          <div className="m-auto max-w-[240px] text-center text-[12.5px] text-muted">
            <Sparkles size={28} className="mx-auto mb-2 text-accent opacity-70" />
            <p className="mb-1 font-medium text-fg">Wobei kann ich helfen?</p>
            <p>Zum Beispiel: „Formel mit Summenzeichen und danach e^x + 2 · 3“</p>
            {needsToken && (
              <p className="mt-3 rounded-lg bg-surface-2 px-3 py-2 text-[12px] ring-1 ring-line">
                Für den Assistenten brauchst du einen eigenen API-Token, z. B. von der SAIA Academic Cloud.{" "}
                <button type="button" onClick={() => useView.getState().setSettingsOpen(true, "ki")}
                  className="font-medium text-accent hover:underline">
                  Token eintragen
                </button>
              </p>
            )}
          </div>
        ) : messages.map((m) => <Bubble key={m.id} message={m} />)}
      </div>

      <div className="shrink-0 border-t border-line p-3">
        <ContextBar context={context} off={contextOff} setOff={setContextOff} />
        {usable && (
          <div className="mb-2 flex flex-wrap gap-1" role="group" aria-label="Schnellaktionen">
            {QUICK_ACTIONS.map((a) => (
              <button key={a.id} type="button" disabled={busy} onClick={() => quick(a.prompt, a.label)}
                className="rounded-full border border-line-strong bg-surface px-2.5 py-0.5 text-[11.5px] text-fg
                  transition-colors hover:border-accent hover:bg-accent/10 disabled:cursor-not-allowed
                  disabled:opacity-40">
                {a.label}
              </button>
            ))}
          </div>
        )}
        <div className="flex items-end gap-2 rounded-xl border border-line-strong bg-surface-2 p-1.5
          focus-within:border-accent">
          <textarea
            ref={input}
            data-ki-input
            aria-label="Nachricht an den KI-Assistenten"
            placeholder={!contextOff && (context.kind === "entry" || context.kind === "selection")
              ? "Frage zum Text stellen…" : "Frage stellen…"}
            rows={1}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={onKeyDown}
            className="max-h-36 min-h-[28px] flex-1 resize-none bg-transparent px-1.5 py-1 text-[13px] outline-none
              [field-sizing:content] placeholder:text-faint"
          />
          {busy ? (
            <button type="button" onClick={stop} aria-label="Antwort abbrechen" title="Antwort abbrechen"
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-fg text-surface
                transition-opacity hover:opacity-80">
              <Square size={11} fill="currentColor" />
            </button>
          ) : (
            <button type="button" onClick={submit} disabled={!draft.trim()} aria-label="Senden"
              title="Senden (Enter)"
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-accent text-white
                transition-colors hover:bg-accent-dark disabled:cursor-not-allowed disabled:opacity-35">
              <SendHorizontal size={14} />
            </button>
          )}
        </div>
        <p className="mt-1.5 text-[11px] leading-snug text-faint">
          Enter sendet, Umschalt+Enter neue Zeile. Eingaben gehen an den KI-Dienst; der Chat wird nicht gespeichert.
        </p>
      </div>
      <ReplaceDialog />
    </aside>
  );
}
