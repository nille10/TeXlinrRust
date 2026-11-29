import type { ReactNode } from "react";

export function EmptyState({ icon, title, text, children }:
  { icon: ReactNode; title: string; text?: string; children?: ReactNode }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center">
      <div className="text-faint">{icon}</div>
      <h3 className="text-[15px] font-semibold text-fg">{title}</h3>
      {text && <p className="max-w-sm text-muted">{text}</p>}
      {children}
    </div>
  );
}
