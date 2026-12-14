import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ipc, type Choice, type LatexSettings } from "../lib/ipc";
import { reportError } from "../lib/errors";
import { debounced, registerFlush } from "../lib/pending";
import { useProject } from "../state/project";
import { useSchema } from "../state/schema";

/** Rohtexte des Formulars; Autoren und Betreuer als mehrzeiliger Text wie in Java. */
interface Form {
  mode: LatexSettings["mode"];
  coverPage: boolean;
  titel: string;
  artDerArbeit: string;
  fachbereich: string;
  abteilung: string;
  logoLabel: string;
  ort: string;
  datum: string;
  autoren: string;
  betreuer: string;
  pageWidth: number;
  pageUnit: string;
  pageBreakMode: LatexSettings["pageBreakMode"];
  showPageNumbers: boolean;
  preamble: string;
  listOfFigures: boolean;
}

const parseLines = (text: string) => text.split(/\r\n|\r|\n/).map((l) => l.trim()).filter((l) => l !== "");

export function toForm(s: LatexSettings): Form {
  const m = s.metadata;
  return {
    mode: s.mode, coverPage: s.coverPage, titel: m.titel, artDerArbeit: m.artDerArbeit,
    fachbereich: m.fachbereich, abteilung: m.abteilung, logoLabel: s.logoLabel, ort: m.ort,
    datum: m.datum ?? "",
    autoren: m.autoren.join("\n"), betreuer: m.betreuer.join("\n"), pageWidth: s.pageWidth,
    pageUnit: s.pageUnit, pageBreakMode: s.pageBreakMode, showPageNumbers: s.showPageNumbers,
    preamble: s.preamble ?? "",
    listOfFigures: s.listOfFigures ?? false,
  };
}

/** Wie `FormalitiesPanel.getSettings`: Texte getrimmt, leere Zeilen verworfen. */
export function fromForm(f: Form): LatexSettings {
  return {
    mode: f.mode,
    coverPage: f.coverPage,
    metadata: {
      fachbereich: f.fachbereich.trim(), abteilung: f.abteilung.trim(), titel: f.titel.trim(),
      artDerArbeit: f.artDerArbeit.trim(), autoren: parseLines(f.autoren), ort: f.ort.trim(),
      betreuer: parseLines(f.betreuer), datum: f.datum.trim(),
    },
    pageWidth: f.pageWidth,
    pageUnit: f.pageUnit,
    pageBreakMode: f.pageBreakMode,
    showPageNumbers: f.showPageNumbers,
    logoLabel: f.logoLabel,
    preamble: f.preamble,
    listOfFigures: f.listOfFigures,
  };
}

/** Wie `LatexSettings.normalizeLogoLabel`. */
export function normalizeLogoLabel(input: string): string {
  let label = input.trim();
  while (label.startsWith("\\")) label = label.substring(1).trim();
  return label;
}

const input = "h-7 w-[28ch] max-w-full rounded-md border border-line-strong bg-surface px-2 outline-none "
  + "focus:border-accent disabled:opacity-45";

function Section({ title }: { title: string }) {
  return (
    <h3 className="col-span-2 mt-4 mb-0.5 border-b border-line pb-1 text-[12px] font-semibold text-muted first:mt-0">
      {title}
    </h3>
  );
}

function Row({ label, htmlFor, top, children }: { label: string; htmlFor?: string; top?: boolean; children: ReactNode }) {
  return (
    <>
      <label htmlFor={htmlFor} className={`justify-self-end text-right ${top ? "self-start pt-1" : "self-center"}`}>
        {label}
      </label>
      <div className="min-w-0">{children}</div>
    </>
  );
}

/** LaTeX-Formalitäten (ersetzt `FormalitiesPanel`). Jede Änderung wirkt sofort. */
export function FormalitiesView() {
  const pageBreaks = useSchema((s) => s.schema?.pageBreaks ?? []);
  const [form, setForm] = useState<Form | null>(null);
  const [logos, setLogos] = useState<{ label: string; file: string }[]>([]);
  const lastSent = useRef("");

  const sender = useRef(debounced<LatexSettings>(async (settings) => {
    try {
      const saved = await ipc.formalitiesSet(settings);
      const key = JSON.stringify(saved);
      if (key !== lastSent.current) {
        lastSent.current = key;
        useProject.getState().markDirty(true);
      }
    } catch (error) {
      reportError(error, "Formalitäten konnten nicht gespeichert werden");
    }
  }));

  const reloadLogos = async () => {
    try {
      const state = await ipc.imagesRefresh();
      setLogos(state.images.filter((i) => i.label.trim() !== "").map((i) => ({ label: i.label, file: i.fileName })));
      if (state.dirty) useProject.getState().markDirty(true);
    } catch (error) {
      reportError(error);
    }
  };

  useEffect(() => {
    let alive = true;
    void (async () => {
      try {
        const s = await ipc.formalitiesGet();
        if (!alive) return;
        lastSent.current = JSON.stringify(s);
        setForm(toForm(s));
      } catch (error) {
        reportError(error);
      }
    })();
    // Bilder können hinzugekommen sein, während dieser Bereich nicht sichtbar war.
    void reloadLogos();
    const unregister = registerFlush(() => sender.current.flush());
    return () => {
      alive = false;
      void sender.current.flush();
      unregister();
    };
  }, []);

  const change = (patch: Partial<Form>) => {
    setForm((f) => {
      if (!f) return f;
      const next = { ...f, ...patch };
      sender.current.push(fromForm(next));
      return next;
    });
  };

  const logoFiles = useMemo(() => new Map(logos.map((l) => [l.label, l.file])), [logos]);
  if (!form) return null;

  const custom = form.mode === "EXPERT";
  const titlePage = custom && form.coverPage;
  const logo = normalizeLogoLabel(form.logoLabel);
  const logoFile = logoFiles.get(logo);

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-auto">
      <div className="px-5 pt-4 pb-1 text-[16px] font-semibold">Formalitäten</div>
      <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-2 px-5 pt-3 pb-6">
        <Section title="Dokument" />
        <Row label="Dokumentvorlage:" htmlFor="f-mode">
          <select id="f-mode" value={form.mode} onChange={(e) => change({ mode: e.target.value as Form["mode"] })}
            className={input}>
            <option value="STANDARD">Standard – einfacher Artikel</option>
            <option value="EXPERT">Benutzerdefiniert – Studienarbeit mit Titelseite</option>
          </select>
        </Row>
        <Row label="Autoren:" htmlFor="f-autoren" top>
          <textarea id="f-autoren" rows={3} title="Ein Autor pro Zeile" value={form.autoren}
            onChange={(e) => change({ autoren: e.target.value })} className={`${input} h-auto py-1`} />
        </Row>

        <Row label="Datum:" htmlFor="f-datum">
          <input id="f-datum" value={form.datum} placeholder="(heute)"
            title={"Leer lassen für das Datum des Builds (\\today)"}
            onChange={(e) => change({ datum: e.target.value })} className={input} />
        </Row>

        <Row label="Verzeichnisse:">
          <label className="inline-flex items-center gap-2">
            <input type="checkbox" checked={form.listOfFigures}
              onChange={(e) => change({ listOfFigures: e.target.checked })} />
            Abbildungsverzeichnis einfügen
          </label>
        </Row>
        <Row label="Eigene Präambel:" htmlFor="f-preamble" top>
          <div className="flex flex-col gap-0.5">
            <textarea id="f-preamble" rows={5} spellCheck={false} value={form.preamble}
              placeholder={"z. B. \\usepackage{tikz}"}
              title={"Zusätzliche Pakete und Befehle, stehen im Dokument direkt vor \\begin{document}"}
              onChange={(e) => change({ preamble: e.target.value })}
              className={`${input.replace("w-[28ch]", "w-[56ch]")} h-auto py-1 font-mono text-[12px]`} />
            <span className="text-[11px] text-faint">{"Steht direkt vor \\begin{document}, z. B. für \\usepackage"}</span>
          </div>
        </Row>

        <Section title="Titelseite" />
        <Row label="Titelseite:">
          <label className={`inline-flex items-center gap-2 ${custom ? "" : "opacity-45"}`}>
            <input type="checkbox" disabled={!custom} checked={form.coverPage}
              onChange={(e) => change({ coverPage: e.target.checked })} />
            Titelseite und Inhaltsverzeichnis einfügen
          </label>
        </Row>
        <Row label="Titel der Arbeit:" htmlFor="f-titel">
          <input id="f-titel" title="Titel auf der Titelseite" disabled={!titlePage} value={form.titel}
            onChange={(e) => change({ titel: e.target.value })} className={input} />
        </Row>
        <Row label="Art der Arbeit:" htmlFor="f-art">
          <input id="f-art" disabled={!titlePage} value={form.artDerArbeit}
            onChange={(e) => change({ artDerArbeit: e.target.value })} className={input} />
        </Row>
        <Row label="Fachbereich:" htmlFor="f-fb">
          <input id="f-fb" disabled={!titlePage} value={form.fachbereich}
            onChange={(e) => change({ fachbereich: e.target.value })} className={input} />
        </Row>
        <Row label="Abteilung:" htmlFor="f-abt">
          <input id="f-abt" disabled={!titlePage} value={form.abteilung}
            onChange={(e) => change({ abteilung: e.target.value })} className={input} />
        </Row>
        <Row label="Logo (Label):" htmlFor="f-logo">
          <div className="flex flex-col gap-0.5">
            <input id="f-logo" list="f-logo-list" disabled={!titlePage} value={form.logoLabel}
              placeholder="(kein Logo)" onFocus={() => void reloadLogos()}
              title="Label eines Bildes aus dem Bilderordner, z. B. fig:logo. Leer = kein Logo"
              onChange={(e) => change({ logoLabel: e.target.value })} className={input} />
            <datalist id="f-logo-list">
              {logos.map((l) => <option key={l.label} value={l.label}>{`${l.label}  –  ${l.file}`}</option>)}
            </datalist>
            <span className={`h-4 text-[11px] ${logoFile ? "text-faint" : "text-danger"}`}>
              {logo === "" || !titlePage ? "" : logoFile ? `Datei: ${logoFile}` : "Kein Bild mit diesem Label gefunden"}
            </span>
          </div>
        </Row>
        <Row label="Ort:" htmlFor="f-ort">
          <input id="f-ort" disabled={!titlePage} value={form.ort}
            onChange={(e) => change({ ort: e.target.value })} className={input} />
        </Row>
        <Row label="Betreuer:" htmlFor="f-betreuer" top>
          <textarea id="f-betreuer" rows={3} title="Ein Betreuer pro Zeile" disabled={!titlePage} value={form.betreuer}
            onChange={(e) => change({ betreuer: e.target.value })} className={`${input} h-auto py-1`} />
        </Row>

        <Section title="Seite" />
        <Row label="Seitenbreite:" htmlFor="f-width">
          <div className="flex items-center gap-2">
            <input id="f-width" type="number" min={50} max={500} step={1} value={form.pageWidth}
              onChange={(e) => {
                const n = Math.round(Number(e.target.value));
                if (Number.isFinite(n)) change({ pageWidth: Math.max(50, Math.min(500, n)) });
              }}
              className="h-7 w-20 rounded-md border border-line-strong bg-surface px-2 outline-none focus:border-accent" />
            <select aria-label="Einheit" value={form.pageUnit} onChange={(e) => change({ pageUnit: e.target.value })}
              className="h-7 rounded-md border border-line-strong bg-surface px-1.5">
              {["mm", "cm", "inch"].map((u) => <option key={u} value={u}>{u}</option>)}
            </select>
          </div>
        </Row>
        <Row label="Seitenumbrüche:" htmlFor="f-breaks">
          <select id="f-breaks" value={form.pageBreakMode}
            onChange={(e) => change({ pageBreakMode: e.target.value as Form["pageBreakMode"] })} className={input}>
            {pageBreaks.map((c: Choice) => <option key={c.name} value={c.name}>{c.label}</option>)}
          </select>
        </Row>
        <Row label="Seitennummerierung:">
          <label className="inline-flex items-center gap-2">
            <input type="checkbox" checked={form.showPageNumbers}
              onChange={(e) => change({ showPageNumbers: e.target.checked })} />
            Seitenzahlen anzeigen
          </label>
        </Row>
      </div>
    </div>
  );
}
