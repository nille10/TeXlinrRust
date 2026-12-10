# TeXlinr-Website

Dieser Branch enthält nur die Projekt-Website, die GitHub Pages direkt von hier ausliefert
(Settings → Pages → „Deploy from a branch“ → `gh-pages` / `/ (root)`). Der Quellcode der App liegt
auf `main`.

- `index.html` Startseite, `download.html` Downloads, `handbuch.html` Handbuch
- `site.js` Einstellungen (Repo, Spendenlink `donateUrl`) und Download-Logik: Die Download-Seite
  holt die neueste Version beim Aufruf von der GitHub-API und ordnet die Dateien nach Betriebssystem.
- `.nojekyll` schaltet die Jekyll-Verarbeitung von GitHub Pages ab.

Lokal ansehen: `python3 -m http.server`
