import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";

export interface DialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
}

/** Modaler Dialog auf Basis von <dialog> (Fokusfalle und Esc kommen vom Browser). */
export function Dialog({ open, title, onClose, children, footer, width = 560 }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal?.();
    if (!open && dialog.open) dialog.close?.();
  }, [open]);

  return (
    <dialog
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      style={{ width }}
      className="m-auto rounded-xl border border-line bg-surface p-0 text-fg shadow-panel
        backdrop:bg-black/25 open:animate-[dialog-in_160ms_ease-out]"
    >
      {open && (
        <div className="flex max-h-[80vh] flex-col">
          <header className="flex items-center justify-between border-b border-line px-5 py-3">
            <h2 className="text-[14px] font-semibold">{title}</h2>
            <button
              type="button"
              aria-label="Schließen"
              onClick={onClose}
              className="rounded-md p-1 text-muted hover:bg-hover hover:text-fg"
            >
              <X size={16} />
            </button>
          </header>
          <div className="min-h-0 flex-1 overflow-auto px-5 py-4">{children}</div>
          {footer && <footer className="flex justify-end gap-2 border-t border-line px-5 py-3">{footer}</footer>}
        </div>
      )}
    </dialog>
  );
}
