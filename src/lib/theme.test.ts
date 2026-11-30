import { describe, expect, it } from "vitest";
import { applyTheme } from "./theme";
import { DEFAULT_SETTINGS } from "./ipc";

describe("applyTheme", () => {
  it("setzt Klasse und Akzentfarben", () => {
    const root = document.createElement("html");
    applyTheme({ ...DEFAULT_SETTINGS, darkMode: true, accent: "#FA6D7B" }, root);
    expect(root.classList.contains("dark")).toBe(true);
    expect(root.style.getPropertyValue("--accent")).toBe("#FA6D7B");
    applyTheme(DEFAULT_SETTINGS, root);
    expect(root.classList.contains("dark")).toBe(false);
  });
});
