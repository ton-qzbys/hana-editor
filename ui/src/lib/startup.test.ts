import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, type Api, type ProjectInfo } from "./contract";
import { app } from "./state.svelte";

// no DOM in this test run: theme and language only touch the root element
(globalThis as Record<string, unknown>).document ??= { documentElement: { dataset: {}, lang: "" } };

/** A fake of the real core at start: `open_folder("")` is refused, as editor-core's `Project::open` does. */
function realLike(recent: { path: string; name: string; opened_at: string }[], dirs: string[]): { api: Api; opened: string[] } {
  const opened: string[] = [];
  const api = {
    appInfo: async () => ({ version: "0.1.0" }),
    getSettings: async () => ({ ...DEFAULT_SETTINGS }),
    harnessStatus: async () => ({ running: false }),
    recentProjects: async () => recent,
    openFolder: async (path: string): Promise<ProjectInfo> => {
      opened.push(path);
      if (!dirs.includes(path)) throw { kind: "not_found", detail: path };
      return { path, name: path.split("/").pop()!, branch: null, java: null } as unknown as ProjectInfo;
    },
    listDir: async () => [],
  } as unknown as Api;
  return { api, opened };
}

describe("start of the real app", () => {
  it("a first start (no recent folder) never asks for an empty path and starts with no folder", async () => {
    const { api, opened } = realLike([], []);
    await app.init(api, false);
    expect(opened).toEqual([]);
    expect(app.project).toBeNull();
  });

  it("reopens the newest recent folder that still exists", async () => {
    const { api, opened } = realLike(
      [
        { path: "/gone", name: "gone", opened_at: "" },
        { path: "/work/order-service", name: "order-service", opened_at: "" },
      ],
      ["/work/order-service"],
    );
    await app.init(api, false);
    expect(opened).toEqual(["/gone", "/work/order-service"]);
    expect(app.project?.path).toBe("/work/order-service");
  });
});
