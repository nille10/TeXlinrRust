import { BookOpenText, FileCog, Images, ListTree } from "lucide-react";
import type { ReactNode } from "react";
import { useView, type Area } from "../state/view";
import { formatShortcut } from "../lib/platform";
import { useFeatures } from "../state/features";
import { KiButton } from "../ki/KiButton";

const ITEMS: { area: Area; label: string; icon: ReactNode }[] = [
  { area: "tree", label: "Gliederung", icon: <ListTree size={20} strokeWidth={1.75} /> },
  { area: "images", label: "Bilder", icon: <Images size={20} strokeWidth={1.75} /> },
  { area: "formalities", label: "Formalitäten", icon: <FileCog size={20} strokeWidth={1.75} /> },
  { area: "sources", label: "Quellen", icon: <BookOpenText size={20} strokeWidth={1.75} /> },
];

/** Linke Navigationsleiste (ersetzt `NavigationSidebar`). Kürzel CmdOrCtrl+1…4 kommen über das Menü. */
export function Sidebar() {
  const { area, setArea } = useView();
  const kiChat = useFeatures((s) => s.kiChat);
  return (
    <nav aria-label="Bereiche" className="flex w-[84px] shrink-0 flex-col items-center gap-1.5 border-r
      border-line bg-sidebar px-2 pt-3 max-[800px]:w-[56px]">
      {ITEMS.map((item, i) => {
        const active = item.area === area;
        return (
          <button
            key={item.area}
            type="button"
            aria-current={active ? "page" : undefined}
            title={`${item.label} (${formatShortcut(`CmdOrCtrl+${i + 1}`)})`}
            onClick={() => setArea(item.area)}
            className={`flex w-full flex-col items-center gap-1 rounded-lg py-2 text-[11px]
              transition-colors duration-150
              ${active ? "bg-accent text-white shadow-sm" : "text-muted hover:bg-hover hover:text-fg"}`}
          >
            {item.icon}
            <span className="max-[800px]:hidden">{item.label}</span>
          </button>
        );
      })}
      {kiChat && <KiButton />}
    </nav>
  );
}
