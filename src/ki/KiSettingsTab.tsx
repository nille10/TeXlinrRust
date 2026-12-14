import { useEffect, useState, type ReactNode } from "react";
import { KeyRound, RefreshCw, Trash2 } from "lucide-react";
import { Button } from "../components/Button";
import { toAppError } from "../lib/ipc";
import { DEFAULT_BASE_URL, useKi } from "./store";

const INPUT = `h-9 min-w-0 flex-1 rounded-lg border border-line-strong bg-surface-2 px-3 font-mono text-[12.5px]
  outline-none focus:border-accent`;

function Note({ error, children }: { error?: boolean; children: ReactNode }) {
  return <p className={`text-[11.5px] ${error ? "text-danger" : "text-muted"}`}>{children}</p>;
}

/** Einstellungen → KI-Verbindung: Token (nur im Schlüsselspeicher), API-Adresse und Modell. */
export function KiSettingsTab() {
  const { config, tokenMasked, models, loadConnection, saveConfig, saveToken, deleteToken, loadModels } = useKi();
  const [token, setToken] = useState("");
  const [editing, setEditing] = useState(false);
  const [baseUrl, setBaseUrl] = useState(config.baseUrl);
  const [model, setModel] = useState(config.model);
  const [tokenMsg, setTokenMsg] = useState<{ text: string; error?: boolean } | null>(null);
  const [configMsg, setConfigMsg] = useState<{ text: string; error?: boolean } | null>(null);
  const [modelsMsg, setModelsMsg] = useState<{ text: string; error?: boolean } | null>(null);
  const [loadingModels, setLoadingModels] = useState(false);
  const [manual, setManual] = useState(false);

  useEffect(() => {
    void loadConnection();
  }, [loadConnection]);
  // Liste einmal selbst holen, sobald ein Token da ist.
  useEffect(() => {
    if (tokenMasked && useKi.getState().models.length === 0) void loadModels().catch(() => undefined);
  }, [tokenMasked, config.baseUrl, loadModels]);
  useEffect(() => {
    setBaseUrl(config.baseUrl);
    setModel(config.model);
  }, [config]);

  const storeConfig = async (next: { baseUrl: string; model: string }) => {
    if (next.baseUrl === config.baseUrl && next.model === config.model) return;
    try {
      await saveConfig(next);
      setConfigMsg({ text: "Gespeichert." });
    } catch (e) {
      setConfigMsg({ text: toAppError(e).message, error: true });
    }
  };

  const storeToken = async () => {
    try {
      await saveToken(token);
      setToken("");
      setEditing(false);
      setTokenMsg({ text: "Im Schlüsselspeicher gespeichert." });
    } catch (e) {
      setTokenMsg({ text: toAppError(e).message, error: true });
    }
  };

  const removeToken = async () => {
    try {
      await deleteToken();
      setTokenMsg({ text: "Token entfernt." });
    } catch (e) {
      setTokenMsg({ text: toAppError(e).message, error: true });
    }
  };

  const fetchModels = async () => {
    setLoadingModels(true);
    try {
      await loadModels();
      setModelsMsg({ text: `${useKi.getState().models.length} Modelle verfügbar.` });
    } catch (e) {
      setModelsMsg({ text: toAppError(e).message, error: true });
    } finally {
      setLoadingModels(false);
    }
  };

  const showInput = !tokenMasked || editing;
  const useList = models.length > 0 && !manual;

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
        {showInput ? (
          <>
            <input
              id="ki-token"
              type="password"
              autoComplete="off"
              spellCheck={false}
              placeholder="Token einfügen"
              value={token}
              onChange={(e) => setToken(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && token.trim() && void storeToken()}
              className={INPUT.replace("flex-1", "")}
            />
            <div className="flex gap-2">
              <Button variant="primary" className="h-8 flex-1 justify-center" disabled={!token.trim()}
                onClick={() => void storeToken()}>
                Token speichern
              </Button>
              {editing && <Button className="h-8" onClick={() => { setEditing(false); setToken(""); }}>Abbrechen</Button>}
            </div>
          </>
        ) : (
          <div className="flex items-center gap-2">
            <span id="ki-token" className="flex h-9 flex-1 items-center gap-2 rounded-lg border border-line-strong
              bg-surface-2 px-3 font-mono text-[12.5px]" aria-label="Hinterlegter Token">
              <KeyRound size={13} className="text-muted" /> {tokenMasked}
            </span>
            <Button className="h-9" onClick={() => setEditing(true)}>Ändern</Button>
            <Button className="h-9" icon={<Trash2 size={13} />} onClick={() => void removeToken()}>Entfernen</Button>
          </div>
        )}
        {tokenMsg && <Note error={tokenMsg.error}>{tokenMsg.text}</Note>}
        <Note>
          Der Token liegt nur im Schlüsselspeicher des Betriebssystems (Windows: Anmeldeinformationsverwaltung),
          nie in einer Datei, und wird danach nur maskiert angezeigt.
        </Note>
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
            onBlur={() => void storeConfig({ baseUrl, model })}
            className={INPUT}
          />
          <Button className="h-9" disabled={baseUrl === DEFAULT_BASE_URL} title={DEFAULT_BASE_URL}
            onClick={() => {
              setBaseUrl(DEFAULT_BASE_URL);
              void storeConfig({ baseUrl: DEFAULT_BASE_URL, model });
            }}>
            Standard
          </Button>
        </div>
        <Note>Standard ist die SAIA Academic Cloud.</Note>
      </section>

      <section className="flex flex-col gap-2">
        <label htmlFor="ki-model" className="text-[12.5px] font-medium">Modell</label>
        <div className="flex gap-2">
          {useList ? (
            <select
              id="ki-model"
              value={model}
              onChange={(e) => {
                setModel(e.target.value);
                void storeConfig({ baseUrl, model: e.target.value });
              }}
              className={`${INPUT} cursor-pointer`}
            >
              {!models.includes(model) && <option value={model}>{model} (nicht in der Liste)</option>}
              {models.map((m) => <option key={m} value={m}>{m}</option>)}
            </select>
          ) : (
            <input
              id="ki-model"
              spellCheck={false}
              value={model}
              onChange={(e) => setModel(e.target.value)}
              onBlur={() => void storeConfig({ baseUrl, model })}
              className={INPUT}
            />
          )}
          <Button className="h-9" icon={<RefreshCw size={13} className={loadingModels ? "animate-spin" : ""} />}
            disabled={!tokenMasked || loadingModels} onClick={() => void fetchModels()}
            title={tokenMasked ? "Modelle beim Dienst abfragen" : "Zuerst einen Token speichern"}>
            Modelle laden
          </Button>
        </div>
        {models.length > 0 && (
          <button type="button" onClick={() => setManual(!manual)}
            className="self-start text-[11.5px] text-accent hover:underline">
            {manual ? "Aus der Liste wählen" : "Modellnamen selbst eintragen"}
          </button>
        )}
        {modelsMsg && <Note error={modelsMsg.error}>{modelsMsg.text}</Note>}
        {configMsg && <Note error={configMsg.error}>{configMsg.text}</Note>}
      </section>

      <p className="rounded-lg bg-surface-2 px-3 py-2 text-[11.5px] text-muted ring-1 ring-line">
        Datenschutz: Eingaben gehen an den Dienst unter der API-Adresse (Standard: Academic Cloud der GWDG).
        Der Chat wird nicht gespeichert und nicht protokolliert.
      </p>
    </div>
  );
}
