import { SplitPane } from "../components/SplitPane";
import { NoteEditor } from "../editor/NoteEditor";
import { OutlineView } from "../outline/OutlineView";

/** Gliederung oben, Notiz darunter (ersetzt `TreeView`, Anteil 0,6 wie dort). */
export function TreeArea() {
  return (
    <SplitPane direction="vertical" first={<OutlineView />} second={<NoteEditor />} initial={0.6}
      minFirst={120} minSecond={100} />
  );
}
