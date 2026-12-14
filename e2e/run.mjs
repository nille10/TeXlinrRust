// End-to-End-Test der echten App über WebDriver (tauri-driver).
//
// Voraussetzungen: ein Debug-Build (`npx tauri build --debug --no-bundle`), `tauri-driver`
// (`cargo install tauri-driver --locked`) und der WebDriver der Webansicht (Linux:
// `WebKitWebDriver` aus `webkit2gtk-driver`, Windows: `msedgedriver`). macOS bietet keinen
// WebDriver für WKWebView; dort bleibt der manuelle Test laut docs/ABNAHME.md.
//
// Der Test arbeitet nur in einem frischen temporären Ordner: Er kopiert das Beispielprojekt aus
// e2e/fixture dorthin und lässt die App es als zuletzt geöffnetes Projekt laden. Unter Linux
// liegen auch Einstellungen und Logs dort (XDG-Variablen). Unter Windows nutzt die App den
// echten Konfigurationsordner; der Test läuft dort deshalb nur in CI (Umgebungsvariable CI).
//
// Aufruf: node e2e/run.mjs [Pfad zur App]

import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const windows = process.platform === "win32";
const app = resolve(process.argv[2] ?? join(root, "target", "debug", windows ? "texlinr.exe" : "texlinr"));
const IDENTIFIER = "de.texlinr.app";
const PORT = 4444;

const KEY = { ctrl: "", shift: "", enter: "", escape: "", f5: "" };

// ── Vorbereitung ─────────────────────────────────────────────────────────────

if (!existsSync(app)) fail(`App nicht gefunden: ${app}`);
const work = mkdtempSync(join(tmpdir(), "texlinr-e2e-"));
const projectDir = join(work, "Beispiel");
cpSync(join(root, "e2e", "fixture", "Beispiel"), projectDir, { recursive: true });
const projectFile = join(projectDir, "projekt.texlinr");

const env = { ...process.env };
let configDir;
if (windows) {
  if (!process.env.CI) fail("Unter Windows nur in CI: die App würde die echten Einstellungen überschreiben.");
  configDir = join(process.env.APPDATA, IDENTIFIER);
} else if (process.platform === "linux") {
  env.XDG_CONFIG_HOME = join(work, "config");
  env.XDG_DATA_HOME = join(work, "data");
  env.XDG_CACHE_HOME = join(work, "cache");
  configDir = join(env.XDG_CONFIG_HOME, IDENTIFIER);
} else {
  fail("WebDriver wird von Tauri nur unter Linux und Windows unterstützt.");
}
mkdirSync(configDir, { recursive: true });
writeFileSync(join(configDir, "settings.json"), JSON.stringify({ recentProjects: [projectDir] }));

const hasTex = spawnSync("pdflatex", ["--version"], { env }).status === 0;

// ── Minimaler WebDriver-Client ───────────────────────────────────────────────

const base = `http://127.0.0.1:${PORT}`;
let session = "";

async function wd(method, path, body) {
  const res = await fetch(`${base}${path}`, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await res.json();
  if (!res.ok) throw new Error(`${method} ${path}: ${JSON.stringify(json.value)}`);
  return json.value;
}
const s = (path) => `/session/${session}${path}`;
const exec = (script, ...args) => wd("POST", s("/execute/sync"), { script, args });
const elementId = (el) => Object.values(el)[0];
const click = (el) => wd("POST", s(`/element/${elementId(el)}/click`), {});
const type = (el, text) => wd("POST", s(`/element/${elementId(el)}/value`), { text });

/** Drückt eine Tastenkombination, z. B. keys(KEY.ctrl, "s"). */
async function keys(...combo) {
  const down = combo.map((value) => ({ type: "keyDown", value }));
  const up = [...combo].reverse().map((value) => ({ type: "keyUp", value }));
  await wd("POST", s("/actions"), { actions: [{ type: "key", id: "tastatur", actions: [...down, ...up] }] });
  await wd("DELETE", s("/actions"));
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(what, check, timeout = 10_000) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    try {
      last = await check();
      if (last) return last;
    } catch (e) {
      last = e;
    }
    await sleep(150);
  }
  throw new Error(`Zeitüberschreitung: ${what} (zuletzt: ${last})`);
}

const count = (css) => exec(`return document.querySelectorAll(arguments[0]).length`, css);
const text = (css) => exec(`return document.querySelector(arguments[0])?.textContent ?? null`, css);
/** Titel eines Gliederungseintrags (Klick auf die Zeilenmitte träfe evtl. eine Spaltenzelle). */
const treeItem = (title) => exec(
  `return [...document.querySelectorAll('[role=treeitem] span.truncate')]
    .find((e) => e.textContent === arguments[0]) ?? null`,
  title,
);

// ── Testfälle ────────────────────────────────────────────────────────────────

const results = [];
async function step(name, fn) {
  const t = Date.now();
  try {
    await fn();
    results.push({ name, ok: true });
    console.log(`✓ ${name} (${Date.now() - t} ms)`);
  } catch (e) {
    results.push({ name, ok: false });
    console.log(`✗ ${name}\n    ${e.message}`);
  }
}

async function tests() {
  await step("letztes Projekt wird beim Start geöffnet", async () => {
    await waitFor("Gliederung", async () => (await count("[role=treeitem]")) > 5, 30_000);
    if (!(await treeItem("Einleitung"))) throw new Error("Eintrag „Einleitung“ fehlt");
  });

  await step("Eintrag wählen lädt die Notiz", async () => {
    await click(await treeItem("Einleitung"));
    await waitFor("Notiztitel", async () =>
      (await text("[data-note-title]"))?.trim() === "Einleitung");
  });

  await step("Notiz tippen und mit Strg+S speichern", async () => {
    const editor = await wd("POST", s("/element"), { using: "css selector", value: ".cm-content" });
    await click(editor);
    await type(editor, "E2E-Notiz ");
    await waitFor("Text im Editor", async () => (await text(".cm-content"))?.includes("E2E-Notiz"));
    await keys(KEY.ctrl, "s");
    await waitFor("Text in projekt.texlinr", () => readFileSync(projectFile, "utf8").includes("E2E-Notiz"));
  });

  await step("Neuer Eintrag (Strg+W) und Rückgängig (Strg+Z)", async () => {
    // Neue Einträge heißen „Neuer Eintrag“; das Hinzufügen klappt außerdem Teilbäume auf.
    const fresh = () => exec(`return [...document.querySelectorAll('[role=treeitem]')]
      .filter((e) => e.querySelector('span.truncate')?.textContent === 'Neuer Eintrag'
        || e.querySelector('input[aria-label="Titel des Eintrags"]')).length`);
    const before = await fresh();
    await click(await treeItem("Einleitung"));
    await waitFor("Auswahl", () => exec(
      `return document.activeElement?.closest('[data-outline-tree]') !== null
        && document.querySelector('[role=treeitem][aria-selected=true]')?.textContent.includes('Einleitung')`));
    await keys(KEY.ctrl, "w");
    await waitFor("neuer Eintrag", async () => (await fresh()) === before + 1);
    // Titelbearbeitung beenden, Fokus zurück in die Gliederung.
    await keys(KEY.escape);
    await exec(`document.querySelector('[data-outline-tree]').focus()`);
    await keys(KEY.ctrl, "z");
    await waitFor("Eintrag entfernt", async () => (await fresh()) === before);
  });

  await step("Klick auf leere Fläche der Gliederung hebt die Auswahl auf", async () => {
    await click(await treeItem("Einleitung"));
    await waitFor("Auswahl", async () => (await count("[role=treeitem][aria-selected=true]")) === 1);
    // Ganz nach unten scrollen; der Leerraum unter der letzten Zeile liegt dann sichtbar.
    const point = await exec(`const tree = document.querySelector('[data-outline-tree]');
      const scroller = tree.parentElement.parentElement;
      scroller.scrollTop = 1e6;
      const r = tree.getBoundingClientRect();
      const bottom = Math.min(r.bottom, scroller.getBoundingClientRect().bottom);
      return { x: Math.round(r.left + 40), y: Math.round(bottom - 8) };`);
    await wd("POST", s("/actions"), { actions: [{ type: "pointer", id: "maus", parameters: { pointerType: "mouse" },
      actions: [
        { type: "pointerMove", origin: "viewport", x: point.x, y: point.y },
        { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 },
      ] }] });
    await wd("DELETE", s("/actions"));
    await waitFor("keine Auswahl", async () => (await count("[role=treeitem][aria-selected=true]")) === 0);
    await waitFor("Notizfeld leer", async () =>
      (await text("[data-note-title]"))?.trim() === "Kein Element ausgewählt");
  });

  await step("Bereiche wechseln: Bilder, Formalitäten, Quellen", async () => {
    await keys(KEY.ctrl, "2");
    await waitFor("4 Bilder", async () => (await count("[aria-label=Bilder] [role=option]")) === 4);
    await keys(KEY.ctrl, "3");
    await waitFor("Formalitäten", async () => (await count("select[aria-label=Einheit]")) === 1);
    await keys(KEY.ctrl, "4");
    await waitFor("Quellen", async () => (await count("[aria-label=Quellen] [role=option]")) > 0);
    await keys(KEY.ctrl, "1");
    await waitFor("Gliederung", async () => (await count("[role=tree]")) === 1);
  });

  await step("Suche mit zweimal Umschalt", async () => {
    await exec(`document.querySelector('[data-outline-tree]').focus()`);
    await keys(KEY.shift);
    await keys(KEY.shift);
    const input = await waitFor("Suchfeld", () =>
      exec(`return document.querySelector('[role=search] input')`));
    await type(input, "LaTeX");
    await keys(KEY.enter);
    await waitFor("Trefferzähler", async () => /^\d+ \/ \d+/.test((await text("[role=search] span")) ?? ""));
    await keys(KEY.escape);
    await waitFor("Suchfeld zu", async () => (await count("[role=search]")) === 0);
  });

  if (hasTex) {
    await step("PDF bauen (F5) und Vorschau zeigen", async () => {
      await keys(KEY.f5);
      await waitFor("Vorschau", async () => (await count("[aria-label='PDF-Vorschau'] [aria-label='Seite 1']")) === 1,
        180_000).catch(async (e) => {
        throw new Error(`${e.message}; Status: ${await text("footer[role=status]")}; Dialog: ${
          await text("dialog[open]")}`);
      });
    });

    let mark = null;
    await step("Im PDF zeigen (Strg+J) springt zur Überschrift", async () => {
      await click(await treeItem("Einleitung"));
      await exec(`document.querySelector('[data-outline-tree]').focus()`);
      await keys(KEY.ctrl, "j");
      mark = await waitFor("Hervorhebung im PDF", () => exec(`const el = document.querySelector('[data-synctex-flash]');
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return { x: Math.round(r.left + 8), y: Math.round(r.top + r.height / 2) };`));
    });

    await step("Knopf „Im PDF zeigen“ in der Werkzeugleiste", async () => {
      await sleep(2100); // Hervorhebung von eben ist verschwunden
      await click(await wd("POST", s("/element"), { using: "css selector", value: "button[aria-label='Im PDF zeigen']" }));
      await waitFor("Hervorhebung im PDF", async () => (await count("[data-synctex-flash]")) === 1);
    });

    await step("Strg+Klick ins PDF wählt den Eintrag", async () => {
      if (!mark) throw new Error("keine Stelle aus dem vorigen Schritt");
      await click(await treeItem("Grundlagen"));
      await waitFor("anderer Eintrag", async () => (await text("[data-note-title]"))?.trim() === "Grundlagen");
      await wd("POST", s("/actions"), { actions: [
        { type: "key", id: "tastatur", actions: [
          { type: "keyDown", value: KEY.ctrl }, { type: "pause" }, { type: "pause" }, { type: "pause" },
          { type: "keyUp", value: KEY.ctrl },
        ] },
        { type: "pointer", id: "maus", parameters: { pointerType: "mouse" }, actions: [
          { type: "pause" },
          { type: "pointerMove", origin: "viewport", x: mark.x, y: mark.y },
          { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 },
          { type: "pause" },
        ] },
      ] });
      await wd("DELETE", s("/actions"));
      await waitFor("Einleitung gewählt", async () => (await text("[data-note-title]"))?.trim() === "Einleitung");
    });
  } else {
    console.log("– PDF-Build übersprungen (kein pdflatex im PATH)");
  }
}

// ── Ablauf ───────────────────────────────────────────────────────────────────

const driver = spawn("tauri-driver", ["--port", String(PORT)], { env, stdio: ["ignore", "inherit", "inherit"] });
let exitCode = 1;
try {
  await waitFor("tauri-driver", async () => (await fetch(`${base}/status`)).ok, 15_000);
  const created = await wd("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: app } } },
  });
  session = created.sessionId;
  await tests();
  exitCode = results.every((r) => r.ok) ? 0 : 1;
  console.log(`\n${results.filter((r) => r.ok).length} von ${results.length} Schritten bestanden.`);
} catch (e) {
  console.error(e);
} finally {
  if (session) await wd("DELETE", s("")).catch(() => {});
  // Erst warten, bis tauri-driver (und mit ihm die App) beendet ist: Sonst schreibt die App beim
  // Beenden noch in den Arbeitsordner (z. B. Mesa-Shader-Cache), während wir ihn löschen.
  const exited = new Promise((done) => driver.once("exit", done));
  driver.kill();
  await Promise.race([exited, new Promise((done) => setTimeout(done, 5_000))]);
  // Aufräumen darf das Ergebnis nicht kippen: Reste im Temp-Ordner sind nur eine Warnung.
  const cleanup = (dir) => {
    try {
      rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    } catch (e) {
      console.warn(`Warnung: ${dir} konnte nicht gelöscht werden (${e.code ?? e.message}).`);
    }
  };
  if (!process.env.E2E_KEEP) cleanup(work);
  else console.log(`Arbeitsordner: ${work}`);
  if (windows) cleanup(configDir);
}
process.exit(exitCode);

function fail(message) {
  console.error(message);
  process.exit(1);
}
