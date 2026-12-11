import { expect, test } from "@playwright/test";
import { mkdirSync } from "node:fs";

// Lane L1: the tab menu and the second code area.
mkdirSync("e2e/screens", { recursive: true });

test("a tab's right-click menu opens the file to the right; typing there marks the tab unsaved; the split closes", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="tree-build.gradle"]');
  await page.click('[data-testid="tree-settings.gradle"]');
  await page.waitForSelector(".cm-content");
  await page.getByTestId("tab-build.gradle").click({ button: "right" });
  await page.getByRole("menuitem", { name: "เปิดทางขวา" }).click();
  await expect(page.getByTestId("split-pane")).toBeVisible();
  await expect(page.getByTestId("split-editor")).toContainText("toolchain");
  await expect(page.locator('[data-testid="code-editor"] .cm-content')).toContainText("order-service");
  await page.screenshot({ path: "e2e/screens/l1-split-1280-dark.png" });
  await page.getByTestId("split-editor").locator(".cm-content").click();
  await page.keyboard.type("// side ");
  await expect(page.getByTestId("tab-build.gradle").locator(".dot")).toBeVisible();
  await page.keyboard.press("Control+s");
  await expect(page.getByTestId("tab-build.gradle").locator(".dot")).toHaveCount(0);
  // clicking the split file's tab brings it to the main area and closes the split
  await page.getByTestId("tab-build.gradle").click();
  await expect(page.getByTestId("split-pane")).toHaveCount(0);
  await page.getByTestId("tab-build.gradle").click({ button: "right" });
  await page.getByRole("menuitem", { name: "ปิดแท็บอื่น" }).click();
  await expect(page.getByTestId("tab-settings.gradle")).toHaveCount(0);
});
