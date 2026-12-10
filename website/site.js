// Einstellungen der Website. Nur hier anpassen.
const SITE = {
  repo: "nille10/TeXlinrRust",
  // Spendenlink, z. B. "https://github.com/sponsors/nille10", "https://ko-fi.com/…" oder
  // "https://paypal.me/…". Leer lassen, solange es keinen gibt: dann blendet die Seite den
  // Spendenbereich aus.
  donateUrl: "",
  donateLabel: "Projekt unterstützen",
};

const releasesUrl = `https://github.com/${SITE.repo}/releases`;

/** Neueste Version: erst die beim Deploy erzeugte latest.json, sonst direkt die GitHub-API. */
async function loadLatestRelease() {
  const sources = ["latest.json", `https://api.github.com/repos/${SITE.repo}/releases/latest`];
  for (const url of sources) {
    try {
      const res = await fetch(url, { headers: { Accept: "application/vnd.github+json" } });
      if (!res.ok) continue;
      const data = await res.json();
      if (data && data.tag_name) return data;
    } catch {
      // nächste Quelle versuchen
    }
  }
  return null;
}

const PLATFORMS = [
  {
    id: "windows",
    name: "Windows",
    note: "Windows 10 und 11, 64 Bit",
    match: (n) => /\.(msi|exe)$/i.test(n),
    label: (n) => (/\.msi$/i.test(n) ? "MSI-Installer" : "Setup (.exe)"),
  },
  {
    id: "macos",
    name: "macOS",
    note: "Apple Silicon (M1 und neuer)",
    match: (n) => /\.dmg$/i.test(n),
    label: () => "Disk-Image (.dmg)",
  },
  {
    id: "linux",
    name: "Linux",
    note: "Fedora und andere RPM-Distributionen",
    match: (n) => /\.(rpm|deb|AppImage)$/i.test(n),
    label: (n) => `Paket (.${n.split(".").pop()})`,
  },
];

function detectPlatform() {
  const ua = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.userAgent;
  if (/win/i.test(ua)) return "windows";
  if (/mac/i.test(ua)) return "macos";
  if (/linux|x11/i.test(ua)) return "linux";
  return null;
}

function formatSize(bytes) {
  return `${(bytes / 1024 / 1024).toFixed(1).replace(".", ",")} MB`;
}

function formatDate(iso) {
  return new Date(iso).toLocaleDateString("de-DE", { day: "numeric", month: "long", year: "numeric" });
}

function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") node.className = v;
    else node.setAttribute(k, v);
  }
  for (const c of children) node.append(c);
  return node;
}

function renderDownloads(container, release) {
  container.textContent = "";
  const mine = detectPlatform();
  for (const p of PLATFORMS) {
    const assets = release ? release.assets.filter((a) => p.match(a.name)) : [];
    const card = el("div", { class: `card dl-card${p.id === mine ? " recommended" : ""}` });
    if (p.id === mine) card.append(el("span", { class: "badge" }, "Ihr System"));
    card.append(el("h3", {}, p.name), el("p", {}, p.note));
    if (assets.length > 0) {
      const list = el("ul");
      for (const a of assets) {
        list.append(
          el(
            "li",
            {},
            el("a", { class: "btn", href: a.browser_download_url }, p.label(a.name), el("span", { class: "size" }, formatSize(a.size))),
          ),
        );
      }
      card.append(list);
    } else {
      card.append(el("p", {}, el("a", { href: releasesUrl }, "Auf GitHub ansehen")));
    }
    container.append(card);
  }
}

function applyDonate() {
  const hasDonate = SITE.donateUrl !== "";
  document.querySelectorAll("[data-donate]").forEach((node) => {
    if (!hasDonate) {
      node.hidden = true;
      return;
    }
    if (node.tagName === "A") {
      node.href = SITE.donateUrl;
      if (!node.textContent.trim()) node.textContent = SITE.donateLabel;
    }
  });
}

document.addEventListener("DOMContentLoaded", async () => {
  applyDonate();
  document.querySelectorAll("[data-releases]").forEach((a) => (a.href = releasesUrl));

  const versionNodes = document.querySelectorAll("[data-version]");
  const downloads = document.getElementById("downloads");
  if (versionNodes.length === 0 && !downloads) return;

  const release = await loadLatestRelease();
  versionNodes.forEach((node) => {
    node.textContent = release
      ? `Aktuelle Version ${release.tag_name.replace(/^v/, "")} vom ${formatDate(release.published_at)}`
      : "Noch keine Version veröffentlicht";
  });
  const notes = document.getElementById("release-link");
  if (notes && release) {
    notes.href = release.html_url;
    notes.hidden = false;
  }
  if (downloads) renderDownloads(downloads, release);
});
