import { BookOpenText, FileCog, Images } from "lucide-react";
import { EmptyState } from "../components/EmptyState";
import { useView } from "../state/view";
import { StartScreen } from "./StartScreen";

/** Inhalt des gewählten Bereichs (ersetzt `WorkspacePanel`). */
export function WorkArea() {
  const area = useView((s) => s.area);
  const noProject = "Öffne oder erstelle zuerst ein Projekt.";
  return (
    <main className="flex min-w-0 flex-1 flex-col bg-surface">
      {area === "tree" && <StartScreen />}
      {area === "images" && <EmptyState icon={<Images size={36} />} title="Bilder" text={noProject} />}
      {area === "formalities" && <EmptyState icon={<FileCog size={36} />} title="Formalitäten" text={noProject} />}
      {area === "sources" && <EmptyState icon={<BookOpenText size={36} />} title="Quellen" text={noProject} />}
    </main>
  );
}
