import { inTauri, ipc, toAppError } from "./ipc";
import { useToasts } from "../state/toast";

/** Zeigt einen Fehler als Toast und schreibt ihn ins App-Log. */
export function reportError(error: unknown, context?: string): void {
  const appError = toAppError(error);
  const text = context ? `${context}: ${appError.message}` : appError.message;
  useToasts.getState().push("error", text);
  if (inTauri()) {
    ipc.log("error", `[${appError.code}] ${text}`).catch(() => {});
  } else {
    console.error(text, error);
  }
}

/** Fängt unbehandelte Fehler im Frontend ab. */
export function installGlobalErrorHandlers(): void {
  window.addEventListener("error", (e) => reportError(e.error ?? e.message, "Unerwarteter Fehler"));
  window.addEventListener("unhandledrejection", (e) => reportError(e.reason, "Unerwarteter Fehler"));
}
