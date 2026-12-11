import { describe, expect, it } from "vitest";
import { COMMANDS, EVENTS } from "./contract";
import { listenerOf, methodOf } from "./api";

describe("api names", () => {
  it("turns commands into methods and events into listeners", () => {
    expect(methodOf("save_settings")).toBe("saveSettings");
    expect(listenerOf("file_changed")).toBe("onFileChanged");
    expect(listenerOf("ai_chat_chunk")).toBe("onAiChatChunk");
  });
  it("makes a different method for every command and listener", () => {
    const names = [...COMMANDS.map(methodOf), ...EVENTS.map(listenerOf)];
    expect(new Set(names).size).toBe(names.length);
  });
});
