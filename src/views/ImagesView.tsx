import { useCallback, useEffect, useRef, useState } from "react";
import { message } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ImageOff } from "lucide-react";
import { inTauri, ipc, onEvent, type ImageRow, type ImagesState, type ImportedImages } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { pdfThumbnail } from "../lib/pdf";
import { Button } from "../components/Button";
import { InputDialog } from "../dialogs/Prompts";
import { useProject } from "../state/project";
import { useSchema } from "../state/schema";

async function showError(text: string) {
  if (inTauri()) await message(text, { title: "Bilder", kind: "error" });
  else reportError(text);
}

// ── Vorschaubilder ───────────────────────────────────────────────────────────

const thumbCache = new Map<string, Promise<string>>();

function thumbnail(img: ImageRow, max: number): Promise<string> {
  const key = `${img.fileName}|${img.lastModified}|${img.size}|${max}`;
  let p = thumbCache.get(key);
  if (!p) {
    p = ipc.imageThumbnail(img.fileName, max).then((bytes) => {
      if (img.fileName.toLowerCase().endsWith(".pdf")) return pdfThumbnail(bytes, max);
      return URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
    });
    p.catch(() => thumbCache.delete(key));
    thumbCache.set(key, p);
  }
  return p;
}

function Thumb({ img, max, className }: { img: ImageRow; max: number; className: string }) {
  const [src, setSrc] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let alive = true;
    setSrc(null);
    setFailed(false);
    thumbnail(img, max).then((s) => alive && setSrc(s), () => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [img, max]);
  if (src) return <img src={src} alt="" draggable={false} className={`${className} object-contain`} />;
  return (
    <div className={`${className} flex items-center justify-center text-[12px] text-faint`}>
      {failed ? (max > 300 ? "Keine Vorschau verfügbar" : "–") : (max > 300 ? "Lade Vorschau…" : "…")}
    </div>
  );
}

// ── Bereich ──────────────────────────────────────────────────────────────────

interface Draft {
  fileName: string;
  placement: string;
  widthPercent: number;
  caption: string;
  label: string;
}

const draftOf = (img: ImageRow): Draft => ({
  fileName: img.fileName, placement: img.placement, widthPercent: img.widthPercent, caption: img.caption,
  label: img.label,
});

/** Bilderordner des Projekts (ersetzt `ImageManagementPanel`). */
export function ImagesView() {
  const placements = useSchema((s) => s.schema?.placements ?? []);
  const [state, setState] = useState<ImagesState | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [labelError, setLabelError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [dropping, setDropping] = useState(false);
  const pending = useRef(0);
  const grid = useRef<HTMLDivElement>(null);

  const accept = useCallback((next: ImagesState, select?: string | null) => {
    setState(next);
    if (next.dirty) useProject.getState().markDirty(true);
    setSelected((cur) => {
      const want = select !== undefined ? select : cur;
      const found = want !== null ? next.images.find((i) => i.fileName === want) : undefined;
      if (!found) {
        setDraft(null);
        return null;
      }
      if (want !== cur) {
        setDraft(draftOf(found));
        setLabelError(null);
      }
      return found.fileName;
    });
  }, []);

  const refresh = useCallback(async () => {
    try {
      accept(await ipc.imagesRefresh());
    } catch (error) {
      void showError(`Der Bilderordner konnte nicht gelesen werden:\n${(error as { message?: string }).message ?? error}`);
    }
  }, [accept]);

  const imported = useCallback((result: ImportedImages | null) => {
    if (!result) return;
    accept(result.state, result.last ?? undefined);
    if (result.problems.length > 0) {
      void showError(`Nicht alle Dateien konnten übernommen werden:\n\n${result.problems.join("\n")}`);
    }
  }, [accept]);

  // Beim Anzeigen und wenn das Fenster wieder aktiv wird neu einlesen (Dateien von außen).
  useEffect(() => {
    void refresh();
    const unlisten = onEvent("app://focused", () => void refresh());
    return () => {
      void unlisten.then((f) => f());
    };
  }, [refresh]);

  // Dateien aus dem Finder/Explorer: die Pfade kennt nur Rust.
  useEffect(() => {
    if (!inTauri()) return;
    const un = getCurrentWebview().onDragDropEvent((event) => {
      const t = event.payload.type;
      if (t === "enter" || t === "over") setDropping(true);
      else if (t === "leave") setDropping(false);
      else if (t === "drop") {
        setDropping(false);
        void (async () => {
          try {
            let result = await ipc.imagesImportDropped();
            if (!result) {
              await new Promise((r) => setTimeout(r, 60));
              result = await ipc.imagesImportDropped();
            }
            imported(result);
          } catch (error) {
            void showError(`Import fehlgeschlagen:\n${(error as { message?: string }).message ?? error}`);
          }
        })();
      }
    });
    return () => {
      void un.then((f) => f());
    };
  }, [imported]);

  const current = state && selected ? state.images.find((i) => i.fileName === selected) ?? null : null;

  const update = async (patch: Partial<Draft>) => {
    if (!draft) return;
    const next = { ...draft, ...patch };
    setDraft(next);
    pending.current++;
    try {
      const result = await ipc.imageUpdate({ ...next, label: next.label.trim() });
      pending.current--;
      if (pending.current === 0) {
        setState(result.state);
        setLabelError(result.labelError);
        if (result.state.dirty) useProject.getState().markDirty(true);
      }
    } catch (error) {
      pending.current--;
      void showError(`Die Angaben konnten nicht gespeichert werden:\n${(error as { message?: string }).message ?? error}`);
    }
  };

  const remove = async () => {
    if (!current) return;
    try {
      const next = await ipc.imageDelete(current.fileName);
      if (next) accept(next, null);
    } catch (error) {
      void showError(`Die Datei konnte nicht entfernt werden:\n${(error as { message?: string }).message ?? error}`);
    }
  };

  const rename = async (base: string) => {
    if (!current) return;
    try {
      const [next, name] = await ipc.imageRename(current.fileName, base);
      accept(next, name);
      setSelected(name);
      const img = next.images.find((i) => i.fileName === name);
      if (img) setDraft(draftOf(img));
    } catch (error) {
      void showError(`Die Datei konnte nicht umbenannt werden:\n${(error as { message?: string }).message ?? error}`);
    }
  };

  const copyCode = async () => {
    if (!current) return;
    try {
      await ipc.imageCopyLatex(current.fileName);
      setCopied(true);
      setTimeout(() => setCopied(false), 1200);
    } catch (error) {
      reportError(error);
    }
  };

  if (!state) return null;
  const dirName = state.dir.split(/[\\/]/).filter(Boolean).pop() ?? "img";
  const base = current ? current.fileName.replace(/\.[^.]*$/, "") : "";
  const on = current !== null && draft !== null;

  return (
    <div className="flex min-h-0 flex-1 flex-col px-[18px] pt-4 pb-4">
      <header className="flex items-start justify-between gap-3 pb-3">
        <div className="min-w-0">
          <h2 className="text-[18px] font-semibold">Bilder</h2>
          <p className="truncate text-[11px] text-faint" title={state.dir}>{state.dir}</p>
        </div>
        <div className="flex shrink-0 gap-1.5">
          <Button onClick={() => void ipc.imagesImportDialog().then(imported)
            .catch((e) => void showError(`Import fehlgeschlagen:\n${(e as { message?: string }).message ?? e}`))}>
            Bilder hinzufügen…
          </Button>
          <Button onClick={() => void ipc.imagesOpenFolder()
            .catch((e) => void showError(`Der Ordner konnte nicht geöffnet werden:\n${(e as { message?: string }).message ?? e}`))}>
            Ordner öffnen
          </Button>
          <Button onClick={() => void refresh()}>Aktualisieren</Button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1 gap-3">
        {/* Raster */}
        <div
          ref={grid}
          role="listbox"
          aria-label="Bilder"
          tabIndex={0}
          onKeyDown={(e) => {
            if (!current) return;
            if (e.key === "Delete" || e.key === "Backspace") {
              e.preventDefault();
              void remove();
            } else if (e.key === "F2") {
              e.preventDefault();
              setRenaming(true);
            }
          }}
          className={`min-h-0 min-w-0 flex-1 overflow-auto rounded-md bg-surface ring-1 outline-none
            ${dropping ? "ring-2 ring-accent" : "ring-line focus:ring-accent"}`}
        >
          {state.images.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-1 text-center text-faint">
              <ImageOff size={28} />
              <span className="text-[14px] font-semibold">Noch keine Bilder</span>
              <span>Dateien hierher ziehen oder in den Ordner „{dirName}“ kopieren</span>
            </div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,148px)] gap-1 p-2">
              {state.images.map((img) => {
                const sel = img.fileName === selected;
                return (
                  <div
                    key={img.fileName}
                    role="option"
                    aria-selected={sel}
                    title={[img.fileName, img.caption.trim(), img.label.trim()].filter(Boolean).join("\n")}
                    onMouseDown={() => {
                      if (img.fileName !== selected) {
                        setSelected(img.fileName);
                        setDraft(draftOf(img));
                        setLabelError(null);
                      }
                    }}
                    className={`flex w-[148px] flex-col items-center gap-1 rounded-md p-2
                      ${sel ? "bg-accent text-white" : "hover:bg-hover"}`}
                  >
                    <div className="flex h-[96px] w-[128px] items-center justify-center rounded-sm bg-surface-2 ring-1 ring-line">
                      <Thumb img={img} max={256} className="h-[96px] w-[128px]" />
                    </div>
                    <span className="w-full truncate text-center text-[12px]">{img.fileName}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Angaben */}
        <aside className="flex w-[340px] shrink-0 flex-col gap-1.5 overflow-auto [&>*]:shrink-0 rounded-md bg-surface p-3 ring-1 ring-line">
          <div className="flex h-[200px] w-[300px] items-center justify-center self-center rounded-sm bg-surface-2 ring-1 ring-line">
            {current ? <Thumb img={current} max={600} className="h-[200px] w-[300px]" />
              : <span className="text-faint">Bild auswählen</span>}
          </div>
          <div className="truncate font-semibold">{current?.fileName ?? " "}</div>
          <div className="text-[11px] text-faint">{current?.info ?? " "}</div>
          <div className="flex gap-1.5">
            <Button disabled={!on} onClick={() => setRenaming(true)}>Umbenennen…</Button>
            <Button disabled={!on} onClick={() => void remove()}>Entfernen</Button>
          </div>
          <hr className="my-1 border-line" />
          <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-2.5 gap-y-1.5">
            <label htmlFor="i-place">Ausrichtung</label>
            <select id="i-place" disabled={!on} value={draft?.placement ?? ""}
              onChange={(e) => void update({ placement: e.target.value })}
              className="h-7 min-w-0 rounded-md border border-line-strong bg-surface px-1.5 disabled:opacity-45">
              {placements.map((p) => <option key={p.name} value={p.name}>{p.label}</option>)}
            </select>
            <label htmlFor="i-width">Breite</label>
            <div className="flex items-center gap-1.5">
              <input id="i-width" type="number" min={5} max={100} step={5} disabled={!on}
                value={draft?.widthPercent ?? ""}
                onChange={(e) => {
                  const n = Math.round(Number(e.target.value));
                  if (Number.isFinite(n) && e.target.value !== "") void update({ widthPercent: Math.max(5, Math.min(100, n)) });
                }}
                className="h-7 w-16 rounded-md border border-line-strong bg-surface px-1.5 outline-none focus:border-accent
                  disabled:opacity-45" />
              <span>%</span>
              <span>der Textbreite</span>
            </div>
            <label htmlFor="i-caption" className="self-start pt-1">Beschriftung</label>
            <textarea id="i-caption" rows={3} disabled={!on} value={draft?.caption ?? ""}
              onChange={(e) => void update({ caption: e.target.value })}
              className="min-w-0 resize-y rounded-md border border-line-strong bg-surface px-2 py-1 outline-none focus:border-accent
                disabled:opacity-45" />
            <label htmlFor="i-label">Label</label>
            <div className="flex min-w-0 gap-1.5">
              <input id="i-label" disabled={!on} value={draft?.label ?? ""} aria-invalid={labelError !== null}
                onChange={(e) => void update({ label: e.target.value })}
                className={`h-7 min-w-0 flex-1 rounded-md border bg-surface px-2 font-mono text-[12.5px] outline-none
                  disabled:opacity-45 ${labelError ? "border-danger" : "border-line-strong focus:border-accent"}`} />
              <Button disabled={!on} title="Label neu aus dem Dateinamen erzeugen"
                onClick={() => current && void ipc.imageSuggestLabel(current.fileName)
                  .then((label) => update({ label })).catch((e) => reportError(e))}>Neu</Button>
            </div>
            <span />
            <span className="h-4 text-[11px] text-danger">{labelError ?? ""}</span>
          </div>
          <span>LaTeX-Code</span>
          <textarea readOnly aria-label="LaTeX-Code" value={current?.latex ?? ""} rows={7}
            className="min-h-[110px] flex-1 resize-none rounded-md border border-line bg-surface-2 p-2 font-mono text-[12px]
              outline-none" />
          <Button disabled={!on} className="justify-center" onClick={() => void copyCode()}>
            {copied ? "Kopiert!" : "LaTeX-Code kopieren"}
          </Button>
        </aside>
      </div>

      <InputDialog open={renaming} title="Umbenennen" initial={base}
        label={"Neuer Dateiname (ohne Endung):\nUmlaute und Sonderzeichen werden für LaTeX ersetzt."}
        onOk={(v) => void rename(v.trim())} onClose={() => setRenaming(false)} />
    </div>
  );
}
