import { useEffect } from "react";
import { onMenu } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { SplitPane } from "../components/SplitPane";
import { Toaster } from "../components/Toaster";
import { SettingsDialog } from "../settings/SettingsDialog";
import { useView, type Area } from "../state/view";
import { PreviewPane } from "./PreviewPane";
import { Sidebar } from "./Sidebar";
import { StatusBar } from "./StatusBar";
import { Toolbar } from "./Toolbar";
import { WorkArea } from "./WorkArea";

const MENU_AREAS: Record<string, Area> = {
  "view.tree": "tree",
  "view.images": "images",
  "view.formalities": "formalities",
  "view.sources": "sources",
};

/** Hauptfenster (ersetzt `MainWindow`): Toolbar, Sidebar, Arbeitsbereich | Vorschau, Statusleiste. */
export function AppShell() {
  const { previewVisible, setArea, togglePreview, setSettingsOpen } = useView();

  useEffect(() => {
    const unlisten = onMenu((id) => {
      if (id in MENU_AREAS) setArea(MENU_AREAS[id]);
      else if (id === "view.togglePreview") togglePreview();
      else if (id === "settings.open") setSettingsOpen(true);
    });
    return () => {
      unlisten.then((f) => f()).catch((e) => reportError(e));
    };
  }, [setArea, togglePreview, setSettingsOpen]);

  return (
    <div className="flex h-full flex-col">
      <Toolbar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <SplitPane
          direction="horizontal"
          first={<WorkArea />}
          second={<PreviewPane />}
          initial={520}
          minFirst={420}
          minSecond={280}
          showSecond={previewVisible}
        />
      </div>
      <StatusBar />
      <SettingsDialog />
      <Toaster />
    </div>
  );
}
