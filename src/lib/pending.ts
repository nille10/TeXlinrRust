/**
 * Offene Eingaben (entprellte Notiz- und Feldänderungen). Vor jedem Befehl, der den Stand in
 * Rust liest oder ersetzt (Speichern, Build, Gliederungsbefehle, Projektwechsel), werden sie
 * geschrieben – wie `commitEditing()` in der Java-Version.
 */
type Flush = () => Promise<void>;

const flushers = new Set<Flush>();

export function registerFlush(fn: Flush): () => void {
  flushers.add(fn);
  return () => {
    flushers.delete(fn);
  };
}

export async function flushPending(): Promise<void> {
  await Promise.all([...flushers].map((f) => f()));
}

/**
 * Entprellt `send` um `delay` ms; `flush()` schickt einen offenen Wert sofort.
 */
export function debounced<T>(send: (value: T) => Promise<void>, delay = 300) {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pendingValue: { value: T } | null = null;
  let inflight: Promise<void> = Promise.resolve();

  const fire = (): Promise<void> => {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
    if (!pendingValue) return inflight;
    const { value } = pendingValue;
    pendingValue = null;
    inflight = inflight.then(() => send(value)).catch(() => {});
    return inflight;
  };

  return {
    push(value: T) {
      pendingValue = { value };
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => void fire(), delay);
    },
    flush: fire,
    cancel() {
      if (timer) clearTimeout(timer);
      timer = null;
      pendingValue = null;
    },
  };
}
