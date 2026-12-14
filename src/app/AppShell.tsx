import { useEffect } from "react";
import { onEvent, onMenu } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { SplitPane } from "../components/SplitPane";
import { Toaster } from "../components/Toaster";
import { BuildErrorDialog } from "../dialogs/BuildErrorDialog";
import { Prompts } from "../dialogs/Prompts";
import { PdfPreview } from "../preview/PdfPreview";
import { SearchOverlay } from "../search/SearchOverlay";
import { SettingsDialog } from "../settings/SettingsDialog";
import { useProject } from "../state/project";
import { useSchema } from "../state/schema";
import { useView } from "../state/view";
import { useFeatures } from "../state/features";
import { KiPanel } from "../ki/KiPanel";
import { useKi } from "../ki/store";
import * as A from "./actions";
import { handleGlobalKey, runCommand } from "./commands";
import { Sidebar } from "./Sidebar";
import { StatusBar } from "./StatusBar";
import { Toolbar } from "./Toolbar";
import { WorkArea } from "./WorkArea";

/** Hauptfenster (ersetzt `MainWindow`): Toolbar, Sidebar, Arbeitsbereich | Vorschau, Statusleiste. */
export function AppShell() {
  const previewVisible = useView((s) => s.previewVisible);
  const hasProject = useProject((s) => s.snapshot !== null);
  const kiChat = useFeatures((s) => s.kiChat);
  const kiOpen = useKi((s) => s.open) && kiChat;

  useEffect(() => {
    void useSchema.getState().load();
    void useFeatures.getState().load();
    void A.restoreLastProject();
    const unlisten = [
      onMenu((id) => {
        if (!runCommand(id, "menu")) reportError(`Unbekannter Menüeintrag: ${id}`);
      }),
      // Fenster schließen: offene Eingaben schreiben, dann fragt Rust nach dem Speichern.
      onEvent("app://close-requested", () => void A.quit()),
    ];
    window.addEventListener("keydown", handleGlobalKey);
    return () => {
      window.removeEventListener("keydown", handleGlobalKey);
      unlisten.forEach((u) => u.then((f) => f()).catch((e) => reportError(e)));
    };
  }, []);

  return (
    <div className="flex h-full flex-col">
      <Toolbar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <SplitPane
          direction="horizontal"
          first={<WorkArea />}
          second={<PdfPreview />}
          initial={520}
          minFirst={420}
          minSecond={280}
          showSecond={previewVisible}
        />
        {kiOpen && <KiPanel />}
      </div>
      <StatusBar />
      {hasProject && <SearchOverlay />}
      <Prompts />
      <BuildErrorDialog />
      <SettingsDialog />
      <Toaster />
    </div>
  );
}
