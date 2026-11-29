import type { ButtonHTMLAttributes, ReactNode } from "react";

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  shortcut?: string;
  children: ReactNode;
  showLabel?: boolean;
}

/** Werkzeugleisten-Knopf mit Symbol, optional Beschriftung; Tooltip zeigt das Kürzel. */
export function IconButton({ label, shortcut, children, showLabel, className = "", ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={shortcut ? `${label} (${shortcut})` : label}
      className={`inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-[12px] text-fg
        transition-colors duration-150 hover:bg-hover disabled:cursor-not-allowed disabled:opacity-35
        disabled:hover:bg-transparent ${className}`}
      {...rest}
    >
      {children}
      {showLabel && <span>{label}</span>}
    </button>
  );
}
