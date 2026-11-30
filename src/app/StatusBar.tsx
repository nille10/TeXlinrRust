import { useView } from "../state/view";

export function StatusBar() {
  const status = useView((s) => s.status);
  return (
    <footer role="status" className="flex h-6 shrink-0 items-center border-t border-line bg-surface px-3
      text-[11px] text-muted">
      <span className="truncate">{status}</span>
    </footer>
  );
}
