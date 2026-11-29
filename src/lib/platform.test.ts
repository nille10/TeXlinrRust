import { describe, expect, it } from "vitest";
import { formatShortcut, isMac } from "./platform";

describe("formatShortcut", () => {
  it("zeigt macOS-Symbole in fester Reihenfolge", () => {
    expect(formatShortcut("CmdOrCtrl+Shift+N", true)).toBe("⇧⌘N");
    expect(formatShortcut("CmdOrCtrl+Alt+Enter", true)).toBe("⌥⌘↩");
    expect(formatShortcut("F5", true)).toBe("F5");
  });

  it("zeigt deutsche Namen unter Windows", () => {
    expect(formatShortcut("CmdOrCtrl+Shift+N", false)).toBe("Strg+Umschalt+N");
    expect(formatShortcut("CmdOrCtrl+,", false)).toBe("Strg+,");
  });
});

describe("isMac", () => {
  it("erkennt macOS", () => {
    expect(isMac("MacIntel")).toBe(true);
    expect(isMac("Win32")).toBe(false);
  });
});
