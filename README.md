# TeXlinr (Rust + Tauri)

Nachfolger von [TeXlinr](https://github.com/nille10/TeXlinr), neu gebaut mit Rust, Tauri 2 und React.
Die Java-Version wird nicht mehr unterstützt. Website, Download und Handbuch: [texlinr.de](https://texlinr.de)

## Stand

Projekte, Gliederung (mit Drag & Drop und Kontextmenü), Notizeditor mit Formatierungsknöpfen, Suche,
Bilder, Quellen und PDF-Erzeugung laufen. Importiert werden `.tex`-Dateien (inkl. eigener Präambel,
Datum und Abbildungsverzeichnis, die auch in JSON und XML gespeichert werden) und `.bib`-Dateien.
SyncTeX: Strg+Klick in der Vorschau springt zum Eintrag, Strg+J oder „Im PDF zeigen“ zurück ins PDF.
Der KI-Assistent (Strg+K) hilft mit Formeln und Texten; er braucht einen eigenen API-Token, siehe
`docs/KI-CHAT.md`.
Analyse und Entscheidungen stehen in `docs/migration-analysis/` und `docs/architecture/`.

## Voraussetzungen

- Rust (stable, mindestens 1.88)
- Node.js 22
- Linux zusätzlich: `libwebkit2gtk-4.1-dev`, `librsvg2-dev`

## Entwickeln

```bash
npm ci
npm run tauri dev      # App mit Hot Reload
npm test               # Frontend-Tests
npm run e2e            # E2E-Test der echten App per WebDriver
cargo test --workspace # Rust-Tests
npm run tauri build    # Installationspaket
```

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/texlinr-core` | Fachlogik ohne Tauri (Projektformat, Import/Export, LaTeX-Erzeugung, PDF-Build) |
| `src-tauri` | Tauri-App: Befehle, Menü, Einstellungen, Logging |
| `src` | Oberfläche (React, TypeScript, Tailwind) |
| `e2e` | E2E-Test der gebauten App |
| `reference` | Golden-Master-Fälle gegen die Java-Version |
| `docs` | Analyse, Architekturentscheidungen, Abnahme-Checkliste |

Logs liegen im App-Datenordner unter `logs/`; die Stufe lässt sich mit `TEXLINR_LOG=debug` erhöhen.

## Release

1. Version in `Cargo.toml`, `package.json`, `package-lock.json` und `src-tauri/tauri.conf.json`
   erhöhen und die Release-Notes unter `docs/releases/<Version>.md` anlegen.
2. Nach dem Merge auf `main` baut der Workflow `release.yml` die Pakete für Windows, macOS und
   Fedora und legt sie in einen Release-Entwurf `v<Version>` (auch von Hand startbar unter
   Actions → Release).
3. Entwurf auf GitHub prüfen und veröffentlichen. Erst dann entsteht der Tag, und die
   Download-Seite auf texlinr.de zeigt die neue Version automatisch an.

## Website

Die Website [texlinr.de](https://texlinr.de) (Start, Download, Handbuch, Vorlagen) liegt im eigenen
Branch `gh-pages` und wird von GitHub Pages direkt aus diesem Branch ausgeliefert. Sie ist deshalb
nicht Teil von `main`.

## Lizenz

MIT, siehe `LICENSE`.
