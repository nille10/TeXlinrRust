import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { installGlobalErrorHandlers } from "./lib/errors";
import "./styles/index.css";

installGlobalErrorHandlers();

// Desktop-Verhalten im Release-Build: kein Browser-Kontextmenü, kein Neuladen per Strg+R
// (F5 baut das PDF, siehe app/commands.ts).
if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => {
    const target = e.target as HTMLElement;
    if (!target.closest("input, textarea, [contenteditable='true']")) e.preventDefault();
  });
  window.addEventListener("keydown", (e) => {
    const reload = (e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "r";
    if (reload) e.preventDefault();
    if (e.key === "F5") e.preventDefault();
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
