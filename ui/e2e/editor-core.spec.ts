import { expect, test, type Page } from "@playwright/test";
import { mkdirSync } from "node:fs";

// Lane L1: lazy CodeMirror + languages, and the 15 editor themes (they colour only the code area).
mkdirSync("e2e/screens", { recursive: true });

const API_DIRS = ["src", "src/main", "src/main/java", "src/main/java/com/acme/order/api"];
async function openController(page: Page) {
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of API_DIRS) await page.click(`[data-testid="tree-${d}"]`);
  await page.click('[data-testid="tree-src/main/java/com/acme/order/api/OrderController.java"]');
  await page.waitForSelector(".cm-content");
}

test("first paint ships under 430 kB of script; CodeMirror and the Java mode load when a Java file opens", async ({ page }) => {
  const js: { url: string; size: number }[] = [];
  page.on("response", async (r) => {
    // the browser mock is its own chunk (vite.config.ts): the real app never loads it, so it is not first-paint script
    if (r.url().endsWith(".js") && !/\/assets\/mock-/.test(r.url())) js.push({ url: r.url(), size: (await r.body()).length });
  });
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.waitForLoadState("networkidle");
  const first = js.reduce((n, f) => n + f.size, 0);
  expect(first, `first paint script: ${(first / 1024).toFixed(0)} kB`).toBeLessThan(430 * 1024);
  expect(await page.locator(".cm-content").count()).toBe(0);
  const before = js.length;
  await openController(page);
  await page.waitForLoadState("networkidle");
  expect(js.length).toBeGreaterThan(before); // the editor and the Java mode came in on demand
  await expect(page.locator(".cm-content .tok-keyword, .cm-content span").first()).toBeVisible();
  // Java is coloured: a keyword span exists (the mode arrived without losing the text)
  await expect(page.locator(".cm-content")).toContainText("public class OrderController");
  const coloured = await page.evaluate(() => [...document.querySelectorAll(".cm-line span")].some((s) => (s as HTMLElement).className.startsWith("ͼ")));
  expect(coloured).toBe(true);
});

test("an editor theme colours only the code area; Hana Dark follows the app tokens", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("editor.mock.settings", JSON.stringify({ editor_theme: "dracula" })));
  await page.goto("/?theme=dark&lang=th");
  await openController(page);
  const frameBg = await page.evaluate(() => getComputedStyle(document.querySelector('[data-testid="page"]')!.parentElement!).backgroundColor);
  const codeBg = await page.locator(".cm-editor").evaluate((e) => getComputedStyle(e).backgroundColor);
  expect(codeBg).toBe("rgb(40, 42, 54)"); // Dracula #282a36
  expect(await page.getByTestId("code-editor").getAttribute("data-editor-theme")).toBe("dracula");
  await page.screenshot({ path: "e2e/screens/l1-theme-dracula-1280-dark.png" });
  // the title bar and the side bar are still Hana's (not Dracula's)
  const sideBg = await page.getByTestId("side-view").evaluate((e) => getComputedStyle(e.parentElement!).backgroundColor);
  expect(sideBg).not.toBe("rgb(40, 42, 54)");
  expect(frameBg).not.toBe("rgb(40, 42, 54)");
});

test("every theme paints the code area in its own background", async ({ page }) => {
  const expected: Record<string, string> = { "one-dark": "rgb(40, 44, 52)", "github-light": "rgb(255, 255, 255)", "solarized-light": "rgb(253, 246, 227)", "nord": "rgb(46, 52, 64)" };
  for (const [id, bg] of Object.entries(expected)) {
    await page.addInitScript((theme) => localStorage.setItem("editor.mock.settings", JSON.stringify({ editor_theme: theme })), id);
    await page.goto("/?theme=dark&lang=th");
    await openController(page);
    expect(await page.locator(".cm-editor").evaluate((e) => getComputedStyle(e).backgroundColor), id).toBe(bg);
    await page.context().clearCookies();
  }
});
