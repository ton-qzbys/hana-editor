// Copy into the app as ui/src/lib/noNative.test.ts: no native drop-down, tick box or title tooltip anywhere in the app's
// .svelte files (the shared atoms Dropdown / Checkbox / Tooltip replace them).
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { nativeControls } from "../hana-ui/checks/noNative";

describe("own controls only", () => {
  it("no <select>, native tick box or title= in any .svelte file", () => {
    expect(nativeControls(fileURLToPath(new URL("../", import.meta.url)))).toEqual([]);
  });
});
