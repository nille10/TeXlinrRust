import { RotateCcw } from "lucide-react";
import { Dialog } from "../components/Dialog";
import { Switch } from "../components/Switch";
import { Button } from "../components/Button";
import { DEFAULT_SETTINGS, type AppSettings } from "../lib/ipc";
import { useSettings } from "../state/settings";
import { useView } from "../state/view";
import { LatexTab } from "./LatexTab";
import { useFeatures } from "../state/features";
import { KiSettingsTab } from "../ki/KiSettingsTab";

const COLORS: { key: keyof Pick<AppSettings, "accent" | "accentDark" | "accentLight">; label: string }[] = [
  { key: "accent", label: "Akzentfarbe" },
  { key: "accentDark", label: "Akzent (dunkel)" },
  { key: "accentLight", label: "Akzent (hell)" },
];

/** Einstellungen (ersetzt `SettingsWindow`). Änderungen wirken sofort, wie in der Java-Version. */
export function SettingsDialog() {
  const { settingsOpen, setSettingsOpen, settingsTab: tab } = useView();
  const setTab = (t: typeof tab) => setSettingsOpen(true, t);
  const { settings, update } = useSettings();
  const kiChat = useFeatures((s) => s.kiChat);
  const tabs: [typeof tab, string][] = [["general", "Allgemein"], ["colors", "Farben"], ["latex", "LaTeX"]];
  if (kiChat) tabs.push(["ki", "KI-Verbindung"]);

  return (
    <Dialog
      open={settingsOpen}
      title="Einstellungen"
      onClose={() => setSettingsOpen(false)}
      footer={<Button onClick={() => setSettingsOpen(false)}>Schließen</Button>}
    >
      <div role="tablist" className="mb-4 inline-flex rounded-lg bg-surface-2 p-0.5 ring-1 ring-line">
        {tabs.map(([id, label]) => (
          <button
            key={id}
            role="tab"
            type="button"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
            className={`rounded-md px-3 py-1 text-[12.5px] transition-colors
              ${tab === id ? "bg-surface text-fg shadow-sm" : "text-muted hover:text-fg"}`}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "general" && (
        <div className="divide-y divide-line">
          <section className="pb-3">
            <h3 className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">Darstellung</h3>
            <Switch label="Dark Mode" checked={settings.darkMode} onChange={(v) => update({ darkMode: v })} />
            <Switch label="Vollbild" description="Hauptfenster maximieren"
              checked={settings.fullscreen} onChange={(v) => update({ fullscreen: v })} />
          </section>
          <section className="pt-3">
            <h3 className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">Verhalten</h3>
            <Switch label="Letzten Eintrag nach Löschvorgang auswählen"
              checked={settings.selectAfterDelete} onChange={(v) => update({ selectAfterDelete: v })} />
            <Switch label="Icon anzeigen, wenn Eintrag Text enthält"
              checked={settings.showIcon} onChange={(v) => update({ showIcon: v })} />
          </section>
        </div>
      )}

      {tab === "colors" && (
        <div className="flex flex-col gap-1">
          <h3 className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">App-Farben</h3>
          {COLORS.map(({ key, label }) => (
            <label key={key} className="flex items-center justify-between py-1.5">
              <span>{label}</span>
              <span className="flex items-center gap-3">
                <code className="font-mono text-[12px] text-muted">{settings[key].toUpperCase()}</code>
                <input
                  type="color"
                  aria-label={label}
                  value={settings[key]}
                  onChange={(e) => update({ [key]: e.target.value.toUpperCase() })}
                  className="h-7 w-10 cursor-pointer rounded border border-line-strong bg-transparent p-0.5"
                />
              </span>
            </label>
          ))}
          <div className="pt-3">
            <Button
              icon={<RotateCcw size={14} />}
              onClick={() => update({
                accent: DEFAULT_SETTINGS.accent,
                accentDark: DEFAULT_SETTINGS.accentDark,
                accentLight: DEFAULT_SETTINGS.accentLight,
              })}
            >
              Auf Standard zurücksetzen
            </Button>
          </div>
        </div>
      )}

      {tab === "latex" && <LatexTab />}
      {tab === "ki" && kiChat && <KiSettingsTab />}
    </Dialog>
  );
}
