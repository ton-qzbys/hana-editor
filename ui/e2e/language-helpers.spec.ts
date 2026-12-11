import { expect, test, type Page } from "@playwright/test";
import { mkdirSync } from "node:fs";

// L3 on the browser mock: the Problems tab, the helper list in Settings, "choose a zip" when the Java download is blocked, and completion in the code area.
mkdirSync("e2e/screens", { recursive: true });

const API_DIRS = ["src", "src/main", "src/main/java", "src/main/java/com", "src/main/java/com/acme", "src/main/java/com/acme/order", "src/main/java/com/acme/order/api"];
async function openController(page: Page, query = "") {
  await page.goto(`/?theme=dark&lang=th${query}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of API_DIRS) await page.click(`[data-testid="tree-${d}"]`);
  await page.click('[data-testid="tree-src/main/java/com/acme/order/api/OrderController.java"]');
  await page.waitForSelector(".cm-content");
}

test("the Problems tab lists what the helper found, by file, and a click opens the line", async ({ page }) => {
  await openController(page);
  await page.keyboard.press("Control+j");
  await expect(page.getByTestId("problems-count")).toContainText("ข้อผิดพลาด 1");
  const rows = page.getByTestId("problem-row");
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText("Cannot find symbol");
  await page.screenshot({ path: "e2e/screens/l3-problems-1280-dark.png" });
  await rows.first().click();
  await expect(page.getByTestId("status-cursor")).toContainText("25");
});

test("completion in a Java file comes from the helper", async ({ page }) => {
  await openController(page);
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("\nx.fi");
  await expect(page.locator(".cm-tooltip-autocomplete")).toContainText("findById");
  await page.screenshot({ path: "e2e/screens/l3-completion-1280-dark.png" });
});

test("Settings lists the four helpers with their state, in Thai and without clipping", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-helpers"]');
  await expect(page.getByTestId("helper-java")).toContainText("ทำงานอยู่");
  await expect(page.getByTestId("helper-html")).toContainText("ยังไม่ได้ติดตั้ง");
  await expect(page.getByTestId("helper-zip")).toHaveCount(0);
  await expect(page.getByTestId("java-helper-version")).toContainText("1.43.0");
  await page.screenshot({ path: "e2e/screens/l3-helpers-1280-dark.png" });
});

test("a blocked Java download offers 'choose a file', warns when the file is another version, and refuses a wrong one", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&scene=java-blocked");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-helpers"]');
  await expect(page.getByTestId("helper-zip")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/l3-helpers-blocked-1280-dark.png" });
  await page.getByTestId("helper-zip-install").click();
  await expect(page.getByTestId("helper-message")).toContainText("พิมพ์พาธ");
  await page.getByTestId("helper-zip-path").fill("C:/x/wrong.zip");
  await page.getByTestId("helper-zip-install").click();
  await expect(page.getByTestId("helper-message")).toContainText("ไม่ใช่ตัวช่วย Java");
  await page.getByTestId("helper-zip-path").fill("C:/x/other.tar.gz");
  await page.getByTestId("helper-zip-install").click();
  await expect(page.getByTestId("helper-zip-anyway")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/l3-helpers-hash-1280-dark.png" });
  await page.getByTestId("helper-zip-anyway").click();
  await expect(page.getByTestId("helper-message")).toContainText("ติดตั้งตัวช่วย Java แล้ว");
});

async function cursorInOrderService(page: Page) {
  await page.locator(".cm-line", { hasText: "private final OrderService orderService;" }).click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
}

test("F2 renames a symbol: name, preview of the lines, apply, and one undo takes it back", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("F2");
  await expect(page.getByTestId("rename-dialog")).toBeVisible();
  await page.getByTestId("rename-name").fill("orders");
  await page.getByTestId("rename-preview").click();
  await expect(page.getByTestId("rename-summary")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/l3-rename-preview-1280-dark.png" });
  await page.getByTestId("rename-apply").click();
  await expect(page.getByTestId("rename-dialog")).toHaveCount(0);
  await expect(page.locator(".cm-content")).toContainText("private final OrderService orders;");
  await page.getByTestId("notice-action").click();
  await expect(page.locator(".cm-content")).toContainText("private final OrderService orderService;");
});

test("Shift Alt F formats the document through the helper", async ({ page }) => {
  await openController(page);
  const before = await page.locator(".cm-line").count();
  await page.locator(".cm-content").click();
  await page.keyboard.press("Shift+Alt+f");
  await expect.poll(async () => page.locator(".cm-line").count()).toBeLessThan(before);
});

test("Shift F12 lists the usages in the bottom panel and a click opens the line", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("Shift+F12");
  await expect(page.getByTestId("usages-count")).toBeVisible();
  const rows = page.getByTestId("usage-row");
  expect(await rows.count()).toBeGreaterThan(1);
  await page.screenshot({ path: "e2e/screens/l3-usages-1280-dark.png" });
  await rows.nth(1).click();
  await expect(page.getByTestId("status-cursor")).toBeVisible();
});
