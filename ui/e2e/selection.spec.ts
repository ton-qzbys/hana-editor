import { expect, test } from "@playwright/test";

// Review 1, bug 1: the selection was pale lavender on the first drag (CodeMirror's `&light.cm-focused` rule won while focused).
for (const theme of ["dark", "light"]) {
  test(`drag-select with focus uses the theme selection colour (${theme})`, async ({ page }) => {
    await page.goto(`/?theme=${theme}&lang=th`);
    await page.waitForSelector('[data-testid="file-tree"]');
    await page.click('[data-testid="tree-build.gradle"]');
    await page.waitForSelector(".cm-content");
    const line = page.locator(".cm-line").first();
    const box = (await line.boundingBox())!;
    await page.mouse.move(box.x + 4, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + 120, box.y + box.height / 2 + 24, { steps: 4 });
    await page.mouse.up();
    await expect(page.locator(".cm-editor.cm-focused")).toHaveCount(1);
    const got = await page.locator(".cm-selectionBackground").first().evaluate((e) => getComputedStyle(e).backgroundColor);
    const want = await page.evaluate(() => {
      const d = document.createElement("div");
      d.style.backgroundColor = getComputedStyle(document.querySelector(".cm-editor")!).getPropertyValue("--c-code-selection");
      document.body.appendChild(d);
      const c = getComputedStyle(d).backgroundColor;
      d.remove();
      return c;
    });
    expect(got).toBe(want);
    expect(got).not.toBe("rgb(215, 212, 240)");
  });
}

// Review 1, B2 follow-up: the same rule on every named theme, light ones included (the theme sets its own selection colour and the
// workbench tokens must not bring CodeMirror's pale "light focused" rule back).
const NAMED = ["one-dark", "dracula", "tokyo-night", "catppuccin-mocha", "darcula", "github-dark", "nord", "gruvbox-dark", "rose-pine", "monokai", "solarized-dark", "github-light", "solarized-light"];
for (const id of NAMED) {
  test(`drag-select with focus uses the selection colour of ${id}`, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem("editor.mock.settings", JSON.stringify({ editor_theme: t })), id);
    await page.goto("/?theme=dark&lang=th");
    await page.waitForSelector('[data-testid="file-tree"]');
    await page.click('[data-testid="tree-build.gradle"]');
    await page.waitForSelector(".cm-content");
    await expect(page.locator(".cm-editor")).toHaveCSS("--c-code-selection", /#[0-9a-f]{6}/);
    const line = page.locator(".cm-line").first();
    const box = (await line.boundingBox())!;
    await page.mouse.move(box.x + 4, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + 120, box.y + box.height / 2 + 24, { steps: 4 });
    await page.mouse.up();
    await expect(page.locator(".cm-editor.cm-focused")).toHaveCount(1);
    const got = await page.locator(".cm-selectionBackground").first().evaluate((e) => getComputedStyle(e).backgroundColor);
    const want = await page.evaluate(() => {
      const d = document.createElement("div");
      d.style.backgroundColor = getComputedStyle(document.querySelector(".cm-editor")!).getPropertyValue("--c-code-selection");
      document.body.appendChild(d);
      const c = getComputedStyle(d).backgroundColor;
      d.remove();
      return c;
    });
    expect(got).toBe(want);
    expect(got).not.toBe("rgb(215, 212, 240)");
  });
}
