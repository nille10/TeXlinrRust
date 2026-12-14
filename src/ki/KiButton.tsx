import { Sparkles } from "lucide-react";
import { formatShortcut } from "../lib/platform";
import { useKi } from "./store";

/** Runder KI-Knopf unten in der linken Leiste. Öffnet und schließt das Chat-Panel (Strg+K). */
export function KiButton() {
  const open = useKi((s) => s.open);
  const toggle = useKi((s) => s.toggle);
  const label = "KI-Assistent";
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={open}
      title={`${label} (${formatShortcut("CmdOrCtrl+K")})`}
      onClick={toggle}
      className={`mt-auto mb-3 flex h-11 w-11 cursor-pointer items-center justify-center rounded-full
        bg-gradient-to-br from-accent to-accent-dark text-white shadow-md transition-all duration-150
        hover:scale-110 hover:brightness-125 hover:shadow-lg active:scale-100
        focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent
        ${open ? "ring-2 ring-accent-light ring-offset-2 ring-offset-sidebar" : ""}`}
    >
      <Sparkles size={20} strokeWidth={1.9} />
    </button>
  );
}
