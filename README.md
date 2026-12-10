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

Logs liegen im App-Datenordner unter `logs/`; die Stufe lässt sich mit `TEXLINR_LOG=debug` erhöhen.

## Website

Die Projekt-Website (Start, Download, Handbuch) liegt im eigenen Branch `gh-pages` und wird von
GitHub Pages direkt aus diesem Branch ausgeliefert. Sie ist deshalb nicht Teil von `main`.

## Lizenz

MIT, siehe `LICENSE`.
