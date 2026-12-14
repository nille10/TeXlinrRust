import { useState } from "react";
import { Button } from "../components/Button";
import { DEFAULT_BASE_URL, MODEL_SUGGESTIONS, useKi } from "./store";

/** Einstellungen → KI-Verbindung. Phase 1: nur Oberfläche, gespeichert wird noch nichts. */
export function KiSettingsTab() {
  const { model, setModel, baseUrl, setBaseUrl } = useKi();
  const [token, setToken] = useState("");

  return (
    <div className="flex flex-col gap-4">
      <section>
        <h3 className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">KI-Verbindung</h3>
        <p className="text-[12.5px] text-muted">
          Verbinde deinen eigenen Zugang zur SAIA Academic Cloud. Jeder andere OpenAI-kompatible Dienst geht
          auch: dann Adresse und Modell anpassen.
        </p>
      </section>

      <section className="flex flex-col gap-2">
        <label htmlFor="ki-token" className="text-[12.5px] font-medium">API-Token</label>
        <input
          id="ki-token"
          type="password"
          autoComplete="off"
          spellCheck={false}
          placeholder="Token einfügen"
          value={token}
          onChange={(e) => setToken(e.target.value)}
          className="h-9 rounded-lg border border-line-strong bg-surface-2 px-3 font-mono text-[12.5px] outline-none
            focus:border-accent"
        />
        <Button className="h-8 justify-center" disabled title="Kommt in Phase 2">Token speichern</Button>
        <p className="text-[11.5px] text-muted">
          Der Token wird nur im Schlüsselspeicher des Betriebssystems abgelegt (Windows:
          Anmeldeinformationsverwaltung), nie in einer Datei, und danach nur maskiert angezeigt.
          Speichern folgt in Phase 2.
        </p>
      </section>

      <section className="flex flex-col gap-2">
        <label htmlFor="ki-url" className="text-[12.5px] font-medium">API-Adresse</label>
        <div className="flex gap-2">
          <input
            id="ki-url"
            type="url"
            spellCheck={false}
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            className="h-9 min-w-0 flex-1 rounded-lg border border-line-strong bg-surface-2 px-3 font-mono text-[12.5px]
              outline-none focus:border-accent"
          />
          <Button className="h-9" disabled={baseUrl === DEFAULT_BASE_URL} onClick={() => setBaseUrl(DEFAULT_BASE_URL)}
            title={DEFAULT_BASE_URL}>
            Standard
          </Button>
        </div>
        <p className="text-[11.5px] text-muted">Standard ist die SAIA Academic Cloud.</p>
      </section>

      <section className="flex flex-col gap-2">
        <label htmlFor="ki-model" className="text-[12.5px] font-medium">Modell</label>
        <input
          id="ki-model"
          list="ki-models"
          spellCheck={false}
          value={model}
          onChange={(e) => setModel(e.target.value)}
          className="h-9 rounded-lg border border-line-strong bg-surface-2 px-3 font-mono text-[12.5px] outline-none
            focus:border-accent"
        />
        <datalist id="ki-models">
          {MODEL_SUGGESTIONS.map((m) => <option key={m} value={m} />)}
        </datalist>
        <p className="text-[11.5px] text-muted">
          Die Liste der verfügbaren Modelle wird ab Phase 2 direkt bei der Adresse abgefragt.
        </p>
      </section>

      <p className="rounded-lg bg-surface-2 px-3 py-2 text-[11.5px] text-muted ring-1 ring-line">
        Datenschutz: Eingaben und mitgeschickter Text gehen an den Dienst unter der API-Adresse (Standard: Academic
        Cloud der GWDG). Kontext wird nur
        gesendet, wenn er sichtbar angezeigt wird. Der Chat wird nicht gespeichert.
      </p>
    </div>
  );
}
