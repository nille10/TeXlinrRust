import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const kiChat = vi.fn();
const kiCancel = vi.fn(() => Promise.resolve());
vi.mock("../lib/ipc", async (orig) => {
  const actual = await orig<typeof import("../lib/ipc")>();
  return { ...actual, inTauri: () => true, ipc: { ...actual.ipc, kiChat, kiCancel } };
});

const { useKi } = await import("./store");

describe("KI-Store mit Tauri", () => {
  beforeEach(() => {
    kiChat.mockReset();
    useKi.setState({ messages: [], busy: false, open: true });
  });
  afterEach(() => useKi.getState().newChat());

  it("streamt die Antwort in die Nachricht und schickt den Verlauf mit", async () => {
    let finish!: () => void;
    kiChat.mockImplementation((_msgs: unknown, _ctx: unknown, onDelta: (t: string) => void) => {
      onDelta("```latex\n");
      onDelta("\\sum");
      return new Promise<void>((r) => (finish = r));
    });
    useKi.getState().send("Summe bitte");
    expect(kiChat).toHaveBeenCalledWith([{ role: "user", content: "Summe bitte" }], null, expect.any(Function));
    let [, answer] = useKi.getState().messages;
    expect(answer.text).toBe("```latex\n\\sum");
    expect(answer.pending).toBe(true);
    finish();
    await vi.waitFor(() => expect(useKi.getState().busy).toBe(false));
    [, answer] = useKi.getState().messages;
    expect(answer.pending).toBe(false);

    kiChat.mockResolvedValue(undefined);
    useKi.getState().send("Und mit Produkt?");
    expect(kiChat.mock.calls[1][0]).toEqual([
      { role: "user", content: "Summe bitte" },
      { role: "assistant", content: "```latex\n\\sum" },
      { role: "user", content: "Und mit Produkt?" },
    ]);
  });

  it("schickt Kontext mit und zeigt ihn an der Frage", () => {
    kiChat.mockResolvedValue(undefined);
    const ctx = { title: "Theoreme", text: "Satz 1", selection: false, citeKeys: ["k"], target: { node: 4 } };
    useKi.getState().send("Bitte glätten: …", ctx, "Sprachlich glätten");
    expect(kiChat).toHaveBeenCalledWith(
      [{ role: "user", content: "Bitte glätten: …" }],
      { title: "Theoreme", text: "Satz 1", selection: false, citeKeys: ["k"] },
      expect.any(Function),
    );
    const [question] = useKi.getState().messages;
    expect(question.text).toBe("Sprachlich glätten");
    expect(question.context).toEqual({ title: "Theoreme", selection: false, target: { node: 4 } });
  });

  it("zeigt Fehler an der Antwort", async () => {
    kiChat.mockRejectedValue({ code: "no_token", message: "Kein Token" });
    useKi.getState().send("x");
    await vi.waitFor(() => expect(useKi.getState().busy).toBe(false));
    expect(useKi.getState().messages[1].error).toEqual({ code: "no_token", message: "Kein Token" });
  });

  it("Abbrechen behält den bisherigen Text und verwirft spätere Stücke", () => {
    let push!: (t: string) => void;
    kiChat.mockImplementation((_m: unknown, _ctx: unknown, onDelta: (t: string) => void) => {
      push = onDelta;
      return new Promise<void>(() => undefined);
    });
    useKi.getState().send("x");
    push("Teil");
    useKi.getState().stop();
    push(" später");
    expect(kiCancel).toHaveBeenCalled();
    expect(useKi.getState().messages[1]).toMatchObject({ text: "Teil", pending: false });
    expect(useKi.getState().busy).toBe(false);
  });
});
