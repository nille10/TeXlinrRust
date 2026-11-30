import { BookOpenText, FileCog, Images } from "lucide-react";
import { EmptyState } from "../components/EmptyState";
import { useProject } from "../state/project";
import { useView } from "../state/view";
import { FormalitiesView } from "../views/FormalitiesView";
import { ImagesView } from "../views/ImagesView";
import { SourcesView } from "../views/SourcesView";
import { StartScreen } from "./StartScreen";
import { TreeArea } from "./TreeArea";

/** Inhalt des gewählten Bereichs (ersetzt `WorkspacePanel`). */
export function WorkArea() {
  const area = useView((s) => s.area);
  const hasProject = useProject((s) => s.snapshot !== null);
  const noProject = "Öffne oder erstelle zuerst ein Projekt.";
  if (!hasProject) {
    return (
      <main className="flex min-w-0 flex-1 flex-col bg-surface">
        {area === "tree" && <StartScreen />}
        {area === "images" && <EmptyState icon={<Images size={36} />} title="Bilder" text={noProject} />}
        {area === "formalities" && <EmptyState icon={<FileCog size={36} />} title="Formalitäten" text={noProject} />}
        {area === "sources" && <EmptyState icon={<BookOpenText size={36} />} title="Quellen" text={noProject} />}
      </main>
    );
  }
  return (
    <main className="flex min-h-0 min-w-0 flex-1 flex-col bg-surface">
      {area === "tree" && <TreeArea />}
      {area === "images" && <ImagesView />}
      {area === "formalities" && <FormalitiesView />}
      {area === "sources" && <SourcesView />}
    </main>
  );
}
