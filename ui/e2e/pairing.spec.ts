import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// Pairing v1: the Editor asks Hana Harness for its key by itself (no key to paste); the user chooses Allow in Harness.
// The mock Harness answers by scene: pair-allow / pair-deny / pair-expire / pair-wait / pair-nofile.
mkdirSync("e2e/screens", { recursive: true });

const openSettings = async (page: Page, scene: string) => {
  await page.goto(`/?theme=dark&lang=th&scene=${scene}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-harness"]');
};

test("it asks by itself, waits for Allow in Harness, then is connected with no key pasted", async ({ page }) => {
  await openSettings(page, "pair-allow");
  await expect(page.getByTestId("empty-no-harness")).toContainText("รอให้กดอนุญาตใน Hana Harness");
  await expect(page.getByTestId("harness-pair-cancel")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/30-pair-waiting-1280-dark.png" });
  await expect(page.getByTestId("harness-running")).toBeVisible({ timeout: 10_000 });
  await expect(page.getByTestId("harness-key-saved")).toBeVisible();
  await expect(page.getByTestId("status-harness")).toBeVisible();
});

test("cancel stops the wait; nothing is saved", async ({ page }) => {
  await openSettings(page, "pair-wait");
  await expect(page.getByTestId("empty-no-harness")).toContainText("รอให้กดอนุญาต");
  await page.getByTestId("harness-pair-cancel").click();
  await expect(page.getByTestId("empty-no-harness")).not.toContainText("รอให้กดอนุญาต");
  await expect(page.getByTestId("harness-key-saved")).toHaveCount(0);
  // after a cancel the button asks again, and only because the user pressed it
  await page.getByTestId("harness-pair-again").click();
  await expect(page.getByTestId("empty-no-harness")).toContainText("รอให้กดอนุญาต");
});

test("denied and expired say so and offer ขออีกครั้ง; it never asks again by itself", async ({ page }) => {
  await openSettings(page, "pair-deny");
  await expect(page.getByTestId("empty-no-harness")).toContainText("Hana Harness ไม่อนุญาต", { timeout: 10_000 });
  await page.screenshot({ path: "e2e/screens/31-pair-denied-1280-dark.png" });
  await page.getByTestId("harness-recheck").click();
  await expect(page.getByTestId("empty-no-harness")).toContainText("Hana Harness ไม่อนุญาต");
  await page.getByTestId("harness-pair-again").click();
  await expect(page.getByTestId("empty-no-harness")).toContainText("รอให้กดอนุญาต");
  await expect(page.getByTestId("empty-no-harness")).toContainText("Hana Harness ไม่อนุญาต");
  await openSettings(page, "pair-expire");
  await expect(page.getByTestId("empty-no-harness")).toContainText("หมดเวลา", { timeout: 10_000 });
  await expect(page.getByTestId("harness-pair-again")).toBeVisible();
});

test("no Harness found: the line says what to do, the key box stays as the fallback", async ({ page }) => {
  await openSettings(page, "pair-nofile");
  await expect(page.getByTestId("empty-no-harness")).toContainText("ไม่พบ Hana Harness ที่ทำงานอยู่");
  await expect(page.getByTestId("empty-no-harness")).not.toContainText("ไม่ได้ทำงานอยู่");
  await expect(page.getByTestId("harness-key-input")).toBeVisible();
});

test("first run step 4 shows the same pairing line; the page has no accessibility violations", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&scene=first-run");
  for (let i = 0; i < 3; i++) await page.getByTestId("onboard-next").click();
  await expect(page.getByTestId("onboard-harness")).toBeVisible();
  await expect(page.getByTestId("onboard-harness")).toContainText("Hana Harness");
  const r = await new AxeBuilder({ page }).include("[data-testid='onboard-harness']").analyze();
  expect(r.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(", ")}`)).toEqual([]);
});
