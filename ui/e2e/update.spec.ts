import { expect, test, type Page } from "@playwright/test";

/** T9: the update chip and the Settings card, with the browser mock (`?update=offer|failed`). Dark, 1280. */
async function open(page: Page, query = "") {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`/?theme=dark&lang=th${query}`);
  await page.waitForSelector('[data-testid="file-tree"]');
}
async function openSettings(page: Page) {
  await page.click('[data-testid="rail-settings"]');
  await expect(page.getByTestId("settings-page")).toBeVisible();
}

test("no chip when this is the newest version; the card says so after a check", async ({ page }) => {
  await open(page);
  await openSettings(page);
  await page.getByTestId("update-check").click();
  await expect(page.getByTestId("update-state")).toHaveText("เป็นเวอร์ชันล่าสุดแล้ว");
  await expect(page.getByTestId("status-update")).toHaveCount(0);
});

test("an offer: chip in the status bar opens Settings with the notes, Install shows progress", async ({ page }) => {
  await open(page, "&update=offer");
  const chip = page.getByTestId("status-update");
  await expect(chip).toHaveText(/update 0\.1\.1/, { timeout: 10_000 }); // the check starts 3 s after the first paint
  await chip.click();
  await expect(page.getByTestId("settings-page")).toBeVisible();
  await expect(page.getByTestId("update-card")).toBeInViewport();
  await expect(page.getByTestId("update-notes")).toContainText("เปิดโปรเจกต์ใหญ่ได้เร็วขึ้น");
  await page.screenshot({ path: "e2e/screens/update-offer-1280-dark.png" });
  await page.getByTestId("update-install").click();
  await expect(page.getByTestId("update-state")).toContainText("กำลัง download และติดตั้ง");
});

test("a failed last install is said once on the chip and the card", async ({ page }) => {
  await open(page, "&update=failed");
  await expect(page.getByTestId("status-update")).toHaveText(/ติดตั้ง update ไม่สำเร็จ/, { timeout: 10_000 });
  await page.getByTestId("status-update").click();
  await expect(page.getByTestId("update-state")).toContainText("ติดตั้งเวอร์ชัน 0.1.1 ไม่สำเร็จ");
});
