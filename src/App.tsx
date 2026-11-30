import { useEffect } from "react";
import { AppShell } from "./app/AppShell";
import { useSettings } from "./state/settings";

export default function App() {
  const { loaded, load } = useSettings();
  useEffect(() => {
    void load();
  }, [load]);
  // Erst nach dem Laden zeichnen, damit kein heller Blitz im Dark Mode entsteht.
  return loaded ? <AppShell /> : null;
}
