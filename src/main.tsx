import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { installGlobalErrorHandlers } from "./lib/errors";
import "./styles/index.css";

installGlobalErrorHandlers();

// Desktop-Verhalten im Release-Build: kein Browser-Kontextmenü. Neuladen per F5 oder Strg+R
// verhindert der globale Tastatur-Handler (F5 baut das PDF, siehe app/commands.ts).
if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => {
    const target = e.target as HTMLElement;
    if (!target.closest("input, textarea, [contenteditable='true']")) e.preventDefault();
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
