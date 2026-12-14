import { create } from "zustand";
import type { KiTarget } from "../editor/editorBridge";
import { inTauri, ipc, toAppError, type AppError, type KiChatContext, type KiChatMessage, type KiConfig } from "../lib/ipc";

/**
 * Zustand des KI-Assistenten. Der Chat liegt nur im Arbeitsspeicher: kein localStorage, keine
 * Datei, keine Logs mit Inhalten. Schließen des Panels leert ihn. Der Token bleibt in Rust; hier
 * steht nur seine maskierte Form.
 */
export interface KiMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  pending?: boolean;
  error?: AppError;
  /** Was an die KI ging, wenn es von der Anzeige abweicht (Schnellaktionen). */
  sent?: string;
  /** Mitgeschickter Kontext: Titel und Art zur Anzeige, Ziel für „Ersetzen“. */
  context?: { title: string; selection: boolean; target: KiTarget };
}

/** Kontext, der mit einer Frage geht (Text für die KI, Ziel für spätere Übernahme). */
export interface AttachedContext extends KiChatContext {
  target: KiTarget;
}

/** Kontext der Frage, auf die `answerId` antwortet (für Ersetzen/Darunter einfügen). */
export function contextOfAnswer(messages: KiMessage[], answerId: number) {
  const i = messages.findIndex((m) => m.id === answerId);
  for (let j = i - 1; j >= 0; j--) if (messages[j].role === "user") return messages[j].context ?? null;
  return null;
}

/** Standard-Adresse der SAIA Academic Cloud (OpenAI-kompatibel, siehe docs.ai.gwdg.de). */
export const DEFAULT_BASE_URL = "https://chat-ai.academiccloud.de/v1";
export const DEFAULT_MODEL = "meta-llama-3.1-8b-instruct";

/** Vorschläge, bis die echte Liste über „Modelle laden“ kommt. */
export const MODEL_SUGGESTIONS = [DEFAULT_MODEL, "llama-3.3-70b-instruct", "qwen3-32b", "mistral-large-instruct"];

interface KiStore {
  open: boolean;
  messages: KiMessage[];
  busy: boolean;
  config: KiConfig;
  tokenMasked: string | null;
  /** Token-Status wurde aus dem Schlüsselspeicher gelesen. */
  tokenLoaded: boolean;
  models: string[];
  /** Kontext für diesen Chat abgeschaltet (✕). */
  contextOff: boolean;
  setContextOff: (off: boolean) => void;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  newChat: () => void;
  stop: () => void;
  send: (text: string, context?: AttachedContext | null, label?: string) => void;
  loadConnection: () => Promise<void>;
  saveConfig: (config: KiConfig) => Promise<void>;
  saveToken: (token: string) => Promise<void>;
  deleteToken: () => Promise<void>;
  loadModels: () => Promise<void>;
}

let nextId = 1;
/** Nummer der laufenden Anfrage; ältere Antworten werden verworfen. */
let current = 0;
let timer: ReturnType<typeof setTimeout> | null = null;

/** Platzhalter-Antwort außerhalb von Tauri (Vite-Browser). */
export function placeholderAnswer(question: string): string {
  const short = question.length > 60 ? `${question.slice(0, 60)}…` : question;
  return `Platzhalter-Antwort auf „${short}“ (ohne Tauri gibt es keine KI-Verbindung).\n\n`
    + "```latex\n\\sum_{n=1}^{N} \\left(e^{x} + 2 \\cdot 3\\right)\n```\n\nAnnahme: Summe von n = 1 bis N.";
}

export const useKi = create<KiStore>((set, get) => {
  const patchMessage = (id: number, patch: (m: KiMessage) => Partial<KiMessage>) =>
    set((s) => ({ messages: s.messages.map((m) => (m.id === id ? { ...m, ...patch(m) } : m)) }));

  /** Beendet die laufende Antwort; der bisherige Text bleibt stehen. */
  const cancel = () => {
    current++;
    if (timer) clearTimeout(timer);
    timer = null;
    if (get().busy && inTauri()) void ipc.kiCancel().catch(() => undefined);
    set((s) => ({ busy: false, messages: s.messages.map((m) => (m.pending ? { ...m, pending: false } : m)) }));
  };

  return {
    open: false,
    messages: [],
    busy: false,
    config: { baseUrl: DEFAULT_BASE_URL, model: DEFAULT_MODEL },
    tokenMasked: null,
    tokenLoaded: false,
    models: [],
    contextOff: false,
    setContextOff: (contextOff) => set({ contextOff }),

    setOpen: (open) => {
      if (!open) {
        cancel();
        set({ open: false, messages: [], contextOff: false });
      } else {
        set({ open: true });
        void get().loadConnection();
      }
    },
    toggle: () => get().setOpen(!get().open),
    newChat: () => {
      cancel();
      set({ messages: [], contextOff: false });
    },
    stop: cancel,

    send: (raw, context = null, label) => {
      const text = raw.trim();
      if (!text || get().busy) return;
      const history: KiChatMessage[] = [
        ...get().messages
          .filter((m) => !m.error && !m.pending && m.text)
          .map((m) => ({ role: m.role, content: m.sent ?? m.text })),
        { role: "user", content: text },
      ];
      const answerId = nextId + 1;
      const request = ++current;
      set((s) => ({
        busy: true,
        messages: [
          ...s.messages,
          {
            id: nextId++,
            role: "user",
            text: label ?? text,
            sent: label ? text : undefined,
            context: context ? { title: context.title, selection: context.selection, target: context.target } : undefined,
          },
          { id: nextId++, role: "assistant", text: "", pending: true },
        ],
      }));

      if (!inTauri()) {
        timer = setTimeout(() => {
          timer = null;
          if (request !== current) return;
          patchMessage(answerId, () => ({ text: placeholderAnswer(text), pending: false }));
          set({ busy: false });
        }, 450);
        return;
      }

      const sentContext: KiChatContext | null = context
        ? { title: context.title, text: context.text, selection: context.selection, citeKeys: context.citeKeys }
        : null;
      ipc.kiChat(history, sentContext, (delta) => {
        if (request === current) patchMessage(answerId, (m) => ({ text: m.text + delta }));
      })
        .then(() => {
          if (request !== current) return;
          patchMessage(answerId, (m) => (m.text
            ? { pending: false }
            : { pending: false, error: { code: "empty", message: "Der KI-Dienst hat keine Antwort geliefert." } }));
          set({ busy: false });
        })
        .catch((error: unknown) => {
          if (request !== current) return;
          patchMessage(answerId, () => ({ pending: false, error: toAppError(error) }));
          set({ busy: false });
        });
    },

    loadConnection: async () => {
      if (!inTauri()) return;
      try {
        const [config, token] = await Promise.all([ipc.kiConfigGet(), ipc.kiTokenStatus()]);
        set({ config, tokenMasked: token.masked, tokenLoaded: true });
      } catch {
        // Fehler (z. B. Schlüsselspeicher) zeigt der Chat beim Senden verständlich an.
      }
    },
    saveConfig: async (config) => {
      if (!inTauri()) {
        set({ config });
        return;
      }
      const previous = get().config.baseUrl;
      const saved = await ipc.kiConfigSet(config);
      set({ config: saved, models: saved.baseUrl === previous ? get().models : [] });
    },
    saveToken: async (token) => {
      if (!inTauri()) throw toAppError(new Error("Token speichern geht nur in der App."));
      set({ tokenMasked: (await ipc.kiTokenSet(token)).masked });
    },
    deleteToken: async () => {
      if (!inTauri()) return;
      set({ tokenMasked: (await ipc.kiTokenDelete()).masked });
    },
    loadModels: async () => {
      if (!inTauri()) {
        set({ models: MODEL_SUGGESTIONS });
        return;
      }
      set({ models: await ipc.kiModels() });
    },
  };
});
