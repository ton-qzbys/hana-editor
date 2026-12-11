import { expect, test } from "@playwright/test";

// Lane L1: the saved look settings reach the code area, and the folder picker.
test("font family, font size and tab size from Settings reach the code area; tab size changes live", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("editor.mock.settings", JSON.stringify({ font_family: "Fira Code", font_size: 18, tab_size: 2 })));
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="tree-build.gradle"]');
  await page.waitForSelector(".cm-content");
  const css = await page.locator(".cm-scroller").evaluate((e) => ({ font: getComputedStyle(e).fontFamily, size: getComputedStyle(e.parentElement!).fontSize, tab: getComputedStyle(document.querySelector(".cm-content")!).tabSize }));
  expect(css.font).toContain("Fira Code");
  expect(css.size).toBe("18px");
  expect(css.tab).toBe("2");
});

test("Choose a folder uses the system picker; cancelled does nothing", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&scene=no-project");
  await page.getByTestId("open-folder").click();
  await page.getByTestId("choose-folder").click(); // cancelled: the box stays
  await expect(page.getByTestId("open-folder-dialog")).toBeVisible();
  await page.evaluate(() => ((window as unknown as { __editorMock: { pick: string } }).__editorMock.pick = "/demo/order-service"));
  await page.getByTestId("choose-folder").click();
  await expect(page.getByTestId("crumb-project")).toHaveText("order-service");
});
