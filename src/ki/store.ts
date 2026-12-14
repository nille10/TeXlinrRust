import { create } from "zustand";

/**
 * Zustand des KI-Assistenten. Liegt nur im Arbeitsspeicher: kein localStorage, keine Datei,
 * keine Logs mit Inhalten. Schließen des Panels leert den Chat.
 */
export interface KiMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  pending?: boolean;
}

/** Standard-Adresse der SAIA Academic Cloud (OpenAI-kompatibel, siehe docs.ai.gwdg.de). */
export const DEFAULT_BASE_URL = "https://chat-ai.academiccloud.de/v1";

/** Vorschläge für die Modellauswahl; in Phase 2 kommt die Liste von `/v1/models`. */
export const MODEL_SUGGESTIONS = [
  "meta-llama-3.1-8b-instruct",
  "llama-3.3-70b-instruct",
  "qwen3-32b",
  "mistral-large-instruct",
];

interface KiStore {
  open: boolean;
  messages: KiMessage[];
  busy: boolean;
  model: string;
  baseUrl: string;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  newChat: () => void;
  send: (text: string) => void;
  setModel: (model: string) => void;
  setBaseUrl: (baseUrl: string) => void;
}

let nextId = 1;
let timer: ReturnType<typeof setTimeout> | null = null;

function cancelPending() {
  if (timer) clearTimeout(timer);
  timer = null;
}

/** Platzhalter-Antwort (Phase 1, noch ohne KI-Anbindung). */
export function placeholderAnswer(question: string): string {
  const short = question.length > 60 ? `${question.slice(0, 60)}…` : question;
  return `Platzhalter-Antwort auf „${short}“. Die Verbindung zur KI folgt in Phase 2.\n\n`
    + "Beispiel für eine Formel:\n\\sum_{n=1}^{N} \\left(e^{x} + 2 \\cdot 3\\right)";
}

export const useKi = create<KiStore>((set, get) => ({
  open: false,
  messages: [],
  busy: false,
  model: MODEL_SUGGESTIONS[0],
  baseUrl: DEFAULT_BASE_URL,

  setOpen: (open) => {
    if (!open) {
      cancelPending();
      set({ open: false, messages: [], busy: false });
    } else {
      set({ open: true });
    }
  },
  toggle: () => get().setOpen(!get().open),
  newChat: () => {
    cancelPending();
    set({ messages: [], busy: false });
  },
  send: (raw) => {
    const text = raw.trim();
    if (!text || get().busy) return;
    const answerId = nextId + 1;
    set((s) => ({
      busy: true,
      messages: [
        ...s.messages,
        { id: nextId++, role: "user", text },
        { id: nextId++, role: "assistant", text: "", pending: true },
      ],
    }));
    timer = setTimeout(() => {
      timer = null;
      set((s) => ({
        busy: false,
        messages: s.messages.map((m) =>
          m.id === answerId ? { ...m, text: placeholderAnswer(text), pending: false } : m),
      }));
    }, 450);
  },
  setModel: (model) => set({ model }),
  setBaseUrl: (baseUrl) => set({ baseUrl }),
}));
