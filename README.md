# TeXlinr (Rust + Tauri)

Neuaufbau von [TeXlinr](https://github.com/nille10/TeXlinr) mit Rust, Tauri 2 und React.
Die Java-Version bleibt unverändert; dieses Repository ist ein eigenständiges neues Projekt.

## Stand

Phase C: Grundgerüst. Fenster, Menü, Einstellungen (Dunkelmodus, Vollbild, Akzentfarben),
Logging und Fehlerbehandlung laufen. Projekte, Gliederung, Bilder, Quellen und die PDF-Erzeugung
folgen ab Phase D. Siehe `docs/migration-analysis/` und `docs/architecture/`.

## Voraussetzungen

- Rust (stable, mindestens 1.88)
- Node.js 22
- Linux zusätzlich: `libwebkit2gtk-4.1-dev`, `librsvg2-dev`

## Entwickeln

```bash
npm ci
npm run tauri dev      # App mit Hot Reload
npm test               # Frontend-Tests
cargo test --workspace # Rust-Tests
npm run tauri build    # Installationspaket
```

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/texlinr-core` | Fachlogik ohne Tauri (Dateisystem, später Projektformat, LaTeX-Erzeugung) |
| `src-tauri` | Tauri-App: Befehle, Menü, Einstellungen, Logging |
| `src` | Oberfläche (React, TypeScript, Tailwind) |
| `docs` | Analyse und Architekturentscheidungen |
| `website` | Projekt-Website (GitHub Pages): Start, Download, Handbuch |

Logs liegen im App-Datenordner unter `logs/`; die Stufe lässt sich mit `TEXLINR_LOG=debug` erhöhen.

## Website

Die Projekt-Website liegt in `website/` (reines HTML/CSS/JS, kein Build-Schritt) und wird von
`.github/workflows/pages.yml` auf GitHub Pages veröffentlicht: bei Änderungen an `website/` auf `main`,
bei jedem neuen Release und von Hand über „Run workflow“. Beim Deploy schreibt der Workflow die
neueste Version nach `latest.json`; die Download-Seite ordnet die Release-Dateien danach Windows,
macOS und Linux zu. Den Spendenlink trägt man in `website/site.js` unter `donateUrl` ein.

Lokal ansehen: `python3 -m http.server -d website`.

## Lizenz

MIT, siehe `LICENSE`.
