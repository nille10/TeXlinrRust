import { AlertCircle, Info, X } from "lucide-react";
import { useToasts } from "../state/toast";

export function Toaster() {
  const { toasts, dismiss } = useToasts();
  return (
    <div className="pointer-events-none fixed right-4 bottom-10 z-50 flex w-[360px] flex-col gap-2">
      {toasts.map((t) => (
        <div
          key={t.id}
          role={t.kind === "error" ? "alert" : "status"}
          className="pointer-events-auto flex items-start gap-2 rounded-lg border border-line bg-surface
            px-3 py-2.5 shadow-panel animate-[toast-in_180ms_ease-out]"
        >
          {t.kind === "error" ? (
            <AlertCircle size={16} className="mt-0.5 shrink-0 text-danger" />
          ) : (
            <Info size={16} className="mt-0.5 shrink-0 text-accent" />
          )}
          <p className="flex-1 text-[12.5px] select-text">{t.message}</p>
          <button type="button" aria-label="Meldung schließen" onClick={() => dismiss(t.id)}
            className="text-muted hover:text-fg">
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
