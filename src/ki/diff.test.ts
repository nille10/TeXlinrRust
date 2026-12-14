import { describe, expect, it } from "vitest";
import { diffWords } from "./diff";

describe("diffWords", () => {
  it("markiert geänderte Wörter", () => {
    expect(diffWords("das ist falsh", "das ist falsch")).toEqual([
      { kind: "same", text: "das ist " },
      { kind: "removed", text: "falsh" },
      { kind: "added", text: "falsch" },
    ]);
  });
});
