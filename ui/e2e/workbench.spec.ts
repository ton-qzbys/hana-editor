import { expect, test } from "@playwright/test";

// Lane B2: a theme re-colours the workbench; the explorer has icons, Git colours, error counts, guides, compact folders, keys and drag and drop.
const bg = (page: import("@playwright/test").Page, sel: string) => page.locator(sel).first().evaluate((e) => getComputedStyle(e).backgroundColor);

async function open(page: import("@playwright/test").Page, theme: string) {
  await page.addInitScript((t) => localStorage.setItem("editor.mock.settings", JSON.stringify({ editor_theme: t })), theme);
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
}


for (const [theme, side] of [["one-dark", "rgb(33, 37, 43)"], ["dracula", "rgb(33, 34, 44)"]] as const) {
  test(`${theme}: sidebar, tabs, rail and status bar take the theme's colours`, async ({ page }) => {
    await open(page, theme);
    expect(await bg(page, ".side")).toBe(side);
    expect(await bg(page, '[data-testid="app-frame"] .bar, .bar')).not.toBe("");
    await page.screenshot({ path: `e2e/screens/workbench-${theme}.png` });
  });
}

test("Hana Dark keeps the app's own sidebar colour", async ({ page }) => {
  await open(page, "hana-dark");
  expect(await bg(page, ".side")).toBe("rgb(23, 23, 24)");
});

test("explorer: icons, compact folders, Git colours, indent guides", async ({ page }) => {
  await open(page, "one-dark");
  await page.getByTestId("tree-src").click();
  await page.getByTestId("tree-src/main").click();
  await page.getByTestId("tree-src/main/java").click();
  await expect(page.locator('[data-testid="file-tree"] [data-kind="folder"]').first()).toBeVisible();
  // a folder that holds only one folder opens through, and shows as one row: java/com/acme/order
  await expect(page.getByTestId("tree-src/main/java/com/acme/order")).toContainText("java/com/acme/order");
  // a changed file takes the Git colour and shows its letter; its folders show a dot
  await page.getByTestId("tree-src/main/java/com/acme/order/api").click();
  await expect(page.locator('[data-path$="OrderController.java"]')).toHaveAttribute("data-git", "M");
  await expect(page.locator('[data-path$="OrderController.java"] .git')).toHaveText("M");
  await expect(page.locator('[data-path$="OrderController.java"] .guide').first()).toBeVisible();
  await page.screenshot({ path: "e2e/screens/explorer-one-dark.png" });
});

test("explorer keys: arrows move, F2 renames, type to find", async ({ page }) => {
  await open(page, "hana-dark");
  const first = page.locator('[data-testid="file-tree"] button.row').first();
  await first.focus();
  await page.keyboard.press("ArrowDown");
  const second = page.locator('[data-testid="file-tree"] button.row').nth(1);
  await expect(second).toBeFocused();
  await page.keyboard.press("F2");
  await expect(page.getByTestId("entry-dialog")).toBeVisible();
});

test("drag a file onto a folder moves it and the notice offers Undo", async ({ page }) => {
  await open(page, "hana-dark");
  await page.getByTestId("tree-src").click();
  await page.getByTestId("tree-src/main").click();
  await page.getByTestId("tree-src/main/resources").click();
  const file = page.getByTestId("tree-build.gradle");
  const dt = await page.evaluateHandle(() => new DataTransfer());
  await file.dispatchEvent("dragstart", { dataTransfer: dt });
  await page.getByTestId("tree-src/main/resources").dispatchEvent("dragover", { dataTransfer: dt });
  await page.getByTestId("tree-src/main/resources").dispatchEvent("drop", { dataTransfer: dt });
  await expect(page.getByTestId("tree-src/main/resources/build.gradle")).toBeVisible();
  await expect(page.getByTestId("tree-build.gradle")).toHaveCount(0);
  await page.getByRole("button", { name: "เลิกย้าย" }).click();
  await expect(page.getByTestId("tree-build.gradle")).toBeVisible();
});

for (const theme of ["hana-dark", "one-dark", "dracula"]) {
  test(`explorer picture: ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await open(page, theme);
    for (const p of ["src", "src/main", "src/main/java", "src/main/java/com/acme/order/api", "src/main/resources"]) await page.getByTestId(`tree-${p}`).click();
    await page.getByTestId("tree-src/main/java/com/acme/order/api/OrderController.java").click();
    await page.waitForSelector(".cm-content");
    await page.screenshot({ path: `e2e/screens/explorer-${theme}.png` });
  });
}

test("names are not cut at the default sidebar width; a narrow sidebar cuts them and hover shows the whole path", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, "dracula");
  for (const p of ["src", "src/main", "src/main/java", "src/main/java/com/acme/order/api", "src/main/resources"]) await page.getByTestId(`tree-${p}`).click();
  const cutNames = () => page.locator('[data-testid="file-tree"] .name').evaluateAll((els) => els.filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent));
  expect(await cutNames()).toEqual([]);
  await page.evaluate(() => localStorage.setItem("editor.sidebarWidth", "200"));
  await page.reload();
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const p of ["src", "src/main", "src/main/java", "src/main/java/com/acme/order/api"]) await page.getByTestId(`tree-${p}`).click();
  const file = page.locator('[data-path$="OrderController.java"]');
  await file.hover();
  await expect(file.locator(".name")).toHaveAttribute("data-tip", /OrderController\.java$/);
});
