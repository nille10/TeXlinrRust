import { describe, expect, it, vi } from "vitest";

vi.mock(import("./actions"), async (importOriginal) => ({ ...(await importOriginal()), build: vi.fn() }));

import * as A from "./actions";
import { commandForKey, handleGlobalKey } from "./commands";

const key = (init: KeyboardEventInit) => new KeyboardEvent("keydown", { cancelable: true, ...init });

describe("globale Tastenkürzel", () => {
  it("F5 baut das PDF und lädt die Webansicht nicht neu", () => {
    const e = key({ key: "F5" });
    handleGlobalKey(e, true);
    expect(A.build).toHaveBeenCalledTimes(1);
    expect(e.defaultPrevented).toBe(true);
  });

  it("verhindert Neuladen auch in Dialogen, ohne einen Befehl auszuführen", () => {
    const dialog = document.createElement("dialog");
    dialog.setAttribute("open", "");
    document.body.append(dialog);
    vi.mocked(A.build).mockClear();
    const f5 = key({ key: "F5" });
    handleGlobalKey(f5, true);
    const ctrlR = key({ key: "r", ctrlKey: true });
    handleGlobalKey(ctrlR, true);
    expect(A.build).not.toHaveBeenCalled();
    expect(f5.defaultPrevented && ctrlR.defaultPrevented).toBe(true);
    dialog.remove();
  });

  it("ordnet Kürzel wie die Java-Version zu", () => {
    expect(commandForKey(key({ key: "w", ctrlKey: true }), false)).toBe("outline.addSibling");
    expect(commandForKey(key({ key: "s", metaKey: true }), true)).toBe("project.save");
    expect(commandForKey(key({ key: "S", metaKey: true, shiftKey: true }), true)).toBe("project.saveAs");
    expect(commandForKey(key({ key: "2", ctrlKey: true }), false)).toBe("view.images");
    expect(commandForKey(key({ key: "j", ctrlKey: true }), false)).toBe("view.showInPdf");
    expect(commandForKey(key({ key: "j", metaKey: true }), true)).toBe("view.showInPdf");
  });
});
