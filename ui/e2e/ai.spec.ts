import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// L6: the AI side chat and the Harness link on the browser mock (the mock "Harness" streams a canned Thai answer).
mkdirSync("e2e/screens", { recursive: true });

const DIRS = ["src", "src/main", "src/main/java", "src/main/java/com", "src/main/java/com/acme", "src/main/java/com/acme/order", "src/main/java/com/acme/order/api"];
async function openController(page: Page, query = "") {
  await page.goto(`/?theme=dark&lang=th${query}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of DIRS) await page.click(`[data-testid="tree-${d}"]`);
  await page.click('[data-testid="tree-src/main/java/com/acme/order/api/OrderController.java"]');
  await page.waitForSelector(".cm-content");
}
/** Select everything in the open file (CodeMirror's own Ctrl A). */
async function selectSome(page: Page) {
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+a");
}

test("the chat opens from the rail, sends the open file, streams the answer and puts code in the file", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openController(page);
  await page.click('[data-testid="rail-ai"]');
  await expect(page.getByTestId("ai-chat")).toBeVisible();
  await expect(page.getByTestId("ai-empty")).toBeVisible();
  await expect(page.getByTestId("ai-send")).toBeDisabled();
  await expect(page.getByTestId("ai-chip-file")).toContainText("OrderController.java");
  await expect(page.getByText("Claude Sonnet 5.5 ผ่าน Hana Harness")).toBeVisible();

  await page.getByTestId("ai-input").fill("ทำไม customerId เป็น null ได้ ทั้งที่ส่งมาแล้ว");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("ai-user")).toContainText("ทำไม customerId");
  await expect(page.getByTestId("ai-answer")).toContainText("Jackson", { timeout: 5000 });
  await expect(page.getByTestId("ai-to-harness")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/20-ai-chat-1280-dark.png" });

  // "ใส่ในไฟล์": the code block goes in at the cursor
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+Home");
  await page.getByTestId("ai-insert").click();
  await expect(page.locator(".cm-content")).toContainText('@JsonProperty("customerId")');
  await expect(page.getByTestId("tab-OrderController.java")).toContainText("OrderController.java");
  expect(errors).toEqual([]);
});

test("Ctrl L puts the selected lines in the question as a chip; a second chat is a second session; the file chip can come off", async ({ page }) => {
  await openController(page);
  await selectSome(page);
  await page.keyboard.press("Control+l");
  await expect(page.getByTestId("ai-chip-selection")).toContainText(/OrderController\.java:1-\d+/);
  await expect(page.getByTestId("ai-input")).toBeFocused();
  await page.getByTestId("ai-input").fill("อธิบายหน่อย?");
  await page.getByTestId("ai-send").click();
  await expect(page.getByTestId("ai-user").locator(".mchip").first()).toBeVisible();
  await expect(page.getByTestId("ai-answer")).toContainText("Jackson", { timeout: 5000 });
  await page.getByTestId("ai-new").click();
  await expect(page.getByTestId("ai-empty")).toBeVisible();
  await expect(page.locator('[data-testid^="ai-session-"]')).toHaveCount(2);
  await page.getByRole("button", { name: /เอา ไฟล์ OrderController\.java ออกจากคำถาม/ }).click();
  await expect(page.getByTestId("ai-chip-file")).toHaveCount(0);
  await expect(page.getByTestId("ai-add-file")).toBeVisible();
});

test("send to Harness makes a task and says where it waits; the link opens through the system", async ({ page }) => {
  await openController(page);
  await page.click('[data-testid="rail-ai"]');
  await page.getByTestId("ai-input").fill("ทำไม?");
  await page.getByTestId("ai-send").click();
  await expect(page.getByTestId("ai-to-harness")).toBeVisible({ timeout: 5000 });
  await page.getByTestId("ai-to-harness").click();
  await expect(page.getByTestId("ai-handoff")).toContainText("ส่งให้ Harness แล้ว");
  await page.getByTestId("ai-handoff-open").click();
  expect(await page.evaluate(() => (globalThis as unknown as Record<string, string>).__lastHarnessLink)).toBe("hanaharness://open?v=1&thread=t-ord-412");
});

test("without a key the chat says why and Settings takes the key; a wrong key is refused in words; Harness down shows the status chip", async ({ page }) => {
  await openController(page, "&scene=no-key");
  await page.click('[data-testid="rail-ai"]');
  await expect(page.getByTestId("ai-no-harness")).toContainText("ไม่พบ Hana Harness ที่ทำงานอยู่");
  await page.screenshot({ path: "e2e/screens/21-ai-no-key-1280-dark.png" });
  await page.getByTestId("ai-open-settings").click();
  await expect(page.getByTestId("empty-no-harness")).toBeVisible();
  await page.getByTestId("harness-key-input").fill("not-a-key");
  await page.getByTestId("harness-key-save").click();
  await expect(page.getByTestId("harness-key-error")).toContainText("ขึ้นต้นด้วย hhk_");
  await page.getByTestId("harness-key-input").fill("hhk_0123456789abcdef0123456789abcdef");
  await page.getByTestId("harness-key-save").click();
  await expect(page.getByTestId("harness-running")).toContainText("Claude Haiku");
  await expect(page.getByTestId("harness-key-saved")).toBeVisible();
  await expect(page.getByTestId("status-harness")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/22-harness-settings-1280-dark.png" });
  await page.getByTestId("harness-key-forget").click();
  await expect(page.getByTestId("empty-no-harness")).toBeVisible();
});

test("English words follow and the panel has no accessibility violations", async ({ page }) => {
  await page.goto("/?theme=dark&lang=en");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-ai"]');
  await expect(page.getByTestId("ai-empty")).toContainText("Ask about the open code");
  await expect(page.getByText("Claude Sonnet 5.5 through Hana Harness")).toBeVisible();
  const axe = await new AxeBuilder({ page }).include('[data-testid="right-panel"]').analyze();
  expect(axe.violations).toEqual([]);
});

test("ghost text after typing: Tab accepts, Esc dismisses, a language switched off asks nothing; the selection float asks or sends", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openController(page);
  const type = async () => {
    await page.locator(".cm-content").click();
    await page.keyboard.press("Control+End");
    await page.keyboard.press("Enter");
    await page.keyboard.type("orderService.", { delay: 20 });
  };
  await type();
  await expect(page.getByTestId("ghost-text")).toHaveText("create(req.toCommand());");
  await page.screenshot({ path: "e2e/screens/23-ai-ghost-1280-dark.png" });
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("ghost-text")).toHaveCount(0);
  await page.keyboard.press("Backspace");
  await page.keyboard.type(".", { delay: 20 });
  await expect(page.getByTestId("ghost-text")).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("ghost-text")).toHaveCount(0);
  await expect(page.locator(".cm-content")).toContainText("orderService.create(req.toCommand());");
  // the float over a selection (the last line)
  await page.keyboard.press("Shift+Home");
  await expect(page.getByTestId("ai-float")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/24-ai-float-1280-dark.png" });
  await page.getByTestId("ai-float-ask").click();
  await expect(page.getByTestId("ai-chip-selection")).toBeVisible();
  await page.getByTestId("ai-float-send").click();
  await expect(page.getByTestId("ai-handoff-open")).toBeVisible();
  expect(errors).toEqual([]);
});

test("Settings › AI: a language switched off asks the AI nothing", async ({ page }) => {
  await openController(page);
  await page.click('[data-testid="rail-settings"]');
  await page.getByTestId("settings-ai").click();
  await page.getByTestId("setting-ai-lang-java").click();
  await page.click('[data-testid="rail-settings"]');
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Enter");
  await page.keyboard.type("orderService.", { delay: 20 });
  await page.waitForTimeout(700);
  await expect(page.getByTestId("ghost-text")).toHaveCount(0);
});

test("Harness edits live: banner, status chip, hunks to take or refuse, review in Harness; a link opens a file at its line", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openController(page);
  await expect(page.getByTestId("harness-banner")).toContainText("ORD-412");
  await expect(page.getByTestId("harness-banner")).toContainText("1 ก้อน");
  await expect(page.getByTestId("status-harness")).toContainText("กำลังแก้");
  await page.getByTestId("banner-show").click();
  await expect(page.getByTestId("harness-edits")).toBeVisible();
  await expect(page.getByTestId("edits-hunk")).toHaveCount(1);
  await page.screenshot({ path: "e2e/screens/25-harness-edits-1280-dark.png" });
  await page.getByTestId("hunk-why").click();
  await expect(page.getByTestId("ai-input")).toHaveValue(/OrderController\.java/);
  await page.getByTestId("right-tab-edits").click();
  await page.getByTestId("edits-open-harness").click();
  expect(await page.evaluate(() => (globalThis as unknown as Record<string, string>).__lastHarnessLink)).toMatch(/^hanaharness:\/\/open\?v=1&thread=/);
  await page.getByTestId("hunk-accept").click();
  await expect(page.getByTestId("edits-hunk")).toHaveCount(0);
  await expect(page.getByTestId("edits-done")).toBeVisible();
  // a hanaeditor:// link
  await page.evaluate(() => (window as unknown as { __mockOpenLink: (l: unknown) => void }).__mockOpenLink({ path: "build.gradle", line: 2, col: 1, error: null }));
  await expect(page.getByTestId("tab-build.gradle")).toBeVisible();
  await page.evaluate(() => (window as unknown as { __mockOpenLink: (l: unknown) => void }).__mockOpenLink({ path: null, line: null, col: null, error: "engine.linkNewer" }));
  await expect(page.getByTestId("notice")).toBeVisible();
  expect(errors).toEqual([]);
});

test("Harness hunks drawn in the code: removed lines red above, added lines green, buttons and keys act on the hunk", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openController(page);
  await expect(page.getByTestId("inline-hunk")).toHaveCount(1);
  await expect(page.locator(".cm-hunk-removed")).toContainText("orderService.create(req);");
  await expect(page.locator(".cm-hunk-add").first()).toContainText("toCommand");
  await page.locator(".cm-hunk-add").first().scrollIntoViewIfNeeded();
  await page.screenshot({ path: "e2e/screens/26-harness-hunk-inline-1280-dark.png" });
  await page.getByTestId("inline-why").click();
  await expect(page.getByTestId("ai-input")).toHaveValue(/OrderController\.java/);
  // the key on the hunk under the cursor accepts it
  await page.locator(".cm-hunk-add").first().click();
  await page.keyboard.press("Control+Enter");
  await expect(page.getByTestId("inline-hunk")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("a refused hunk with the button leaves no inline block", async ({ page }) => {
  await openController(page);
  await page.getByTestId("inline-reject").click();
  await expect(page.getByTestId("inline-hunk")).toHaveCount(0);
});

// Review 1, bug 5: the chat is never silent. A waiting line at once, the error text when one comes, a "no answer yet" line with a retry.
test("the chat says it is waiting, then that no answer came, and Try again sends the question once more", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("editor.ai.slowMs", "2500"); localStorage.setItem("editor.mock.harnessKey", "hhk_demo_paired_key_1234"); });
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.getByTestId("rail-ai").click();
  await page.getByTestId("ai-input").fill("silent-case ทำไม");
  await page.getByTestId("ai-send").click();
  await expect(page.getByTestId("ai-thinking")).toBeVisible({ timeout: 1000 });
  await expect(page.getByTestId("ai-thinking")).toContainText("วินาที", { timeout: 4000 });
  await expect(page.getByTestId("ai-slow")).toContainText("ยังไม่มีคำตอบ", { timeout: 6000 });
  await page.getByTestId("ai-retry").click();
  await expect(page.getByTestId("ai-user")).toHaveCount(1);
  await expect(page.getByTestId("ai-thinking")).toBeVisible();
});

test("an error from Harness and an empty answer are named in the chat, each with Try again", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("editor.mock.harnessKey", "hhk_demo_paired_key_1234"));
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.getByTestId("rail-ai").click();
  await page.getByTestId("ai-input").fill("error-case");
  await page.getByTestId("ai-send").click();
  await expect(page.getByTestId("ai-error")).toContainText("Harness ตอบไม่ได้");
  await expect(page.getByTestId("ai-retry")).toBeVisible();
  await page.getByTestId("ai-new").click();
  await page.getByTestId("ai-input").fill("empty-case");
  await page.getByTestId("ai-send").click();
  await expect(page.getByTestId("ai-error")).toContainText("ไม่มีข้อความ");
});

// Review 1, bug 6: the float over a selection never covers code (it used to sit on the line above the selection).
test("the selection float sits beside the end of the row and covers no text", async ({ page }) => {
  await openController(page);
  const third = page.locator(".cm-line").nth(8);
  await third.click();
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+End");
  await expect(page.getByTestId("ai-float")).toBeVisible();
  const r = await page.evaluate(() => {
    const f = document.querySelector('[data-testid="ai-float"]')!.getBoundingClientRect();
    const hits: string[] = [];
    document.querySelectorAll(".cm-line").forEach((line, i) => {
      const range = document.createRange();
      range.selectNodeContents(line);
      for (const t of range.getClientRects()) if (t.width > 0 && t.left < f.right && t.right > f.left && t.top < f.bottom - 1 && t.bottom > f.top + 1) hits.push(`line ${i}`);
    });
    return hits;
  });
  expect(r).toEqual([]);
});
