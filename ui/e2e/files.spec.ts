import { expect, test, type Page } from "@playwright/test";
import { mkdirSync } from "node:fs";

// Lane L1: save, save all, encodings, files changed by another program, the tree's right-click menu, opening a folder.
mkdirSync("e2e/screens", { recursive: true });

const API_DIRS = ["src", "src/main", "src/main/java", "src/main/java/com", "src/main/java/com/acme", "src/main/java/com/acme/order", "src/main/java/com/acme/order/api"];
const CTRL = "src/main/java/com/acme/order/api/OrderController.java";
async function openController(page: Page) {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of API_DIRS) await page.click(`[data-testid="tree-${d}"]`);
  await page.click(`[data-testid="tree-${CTRL}"]`);
  await page.waitForSelector(".cm-content");
}
const mock = (page: Page) => ({
  saves: () => page.evaluate(() => (window as unknown as { __editorMock: { saves(): unknown[] } }).__editorMock.saves()),
  read: (p: string) => page.evaluate((x) => (window as unknown as { __editorMock: { read(p: string): string } }).__editorMock.read(x), p),
  touch: (p: string, text: string) => page.evaluate(([x, t]) => (window as unknown as { __editorMock: { touch(p: string, t: string): void } }).__editorMock.touch(x, t), [p, text]),
});

test("Ctrl S saves the file in front and clears the unsaved dot; Save all saves the rest", async ({ page }) => {
  await openController(page);
  await page.locator(".cm-content").click();
  await page.keyboard.type("// one\n");
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toBeVisible();
  await page.keyboard.press("Control+s");
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toHaveCount(0);
  expect(await mock(page).read(CTRL)).toContain("// one");
  expect(await mock(page).saves()).toEqual([{ path: CTRL, encoding: "UTF-8", lineEnding: "LF" }]);
  // two files edited, Save all (Ctrl Alt S)
  await page.keyboard.type("// two\n");
  await page.click('[data-testid="tree-build.gradle"]');
  await page.locator(".cm-content").click();
  await page.keyboard.type("// gradle\n");
  await page.keyboard.press("Control+Alt+s");
  await expect(page.locator(".tab .dot")).toHaveCount(0);
  await expect(page.getByTestId("notice")).toContainText("2");
  expect(await mock(page).read("build.gradle")).toContain("// gradle");
});

test("the encoding and line ending chips change how the file is saved", async ({ page }) => {
  await openController(page);
  await expect(page.getByTestId("status-encoding")).toHaveText("UTF-8");
  await page.getByTestId("status-eol").click();
  await page.getByTestId("status-eol-CRLF").click();
  await expect(page.getByTestId("status-eol")).toHaveText("CRLF");
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toBeVisible(); // changed, not saved
  await page.getByTestId("status-encoding").click();
  await page.screenshot({ path: "e2e/screens/l1-encoding-menu-1280-dark.png" });
  await page.getByTestId("status-encoding-windows-874").click();
  await page.keyboard.press("Control+s");
  expect(await mock(page).saves()).toEqual([{ path: CTRL, encoding: "windows-874", lineEnding: "CRLF" }]);
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toHaveCount(0);
});

test("a file changed by another program loads by itself, or asks when it has typing in it", async ({ page }) => {
  await openController(page);
  await mock(page).touch(CTRL, "// from outside\n");
  await expect(page.locator(".cm-content")).toContainText("from outside");
  await page.locator(".cm-content").click();
  await page.keyboard.type("// mine ");
  await mock(page).touch(CTRL, "// outside again\n");
  await expect(page.getByTestId("disk-changed")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/l1-changed-on-disk-1280-dark.png" });
  await page.getByTestId("disk-keep").click();
  await expect(page.getByTestId("disk-changed")).toHaveCount(0);
  await expect(page.locator(".cm-content")).toContainText("mine");
  await mock(page).touch(CTRL, "// third\n");
  await page.getByTestId("disk-reload").click();
  await expect(page.locator(".cm-content")).toContainText("third");
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toHaveCount(0);
});

test("right-click in the tree: new file, rename, delete with Undo; ignored entries are dimmed", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await expect(page.getByTestId("tree-.env")).toHaveClass(/ignored/);
  await page.getByTestId("tree-build.gradle").click({ button: "right" });
  await page.getByRole("menuitem", { name: "ไฟล์ใหม่" }).click();
  await page.getByTestId("entry-dialog").getByRole("textbox").fill("notes.md");
  await page.getByTestId("entry-ok").click();
  await expect(page.getByTestId("tree-notes.md")).toBeVisible();
  await expect(page.getByTestId("tab-notes.md")).toBeVisible();
  await page.getByTestId("tree-notes.md").click({ button: "right" });
  await page.getByRole("menuitem", { name: "เปลี่ยนชื่อ" }).click();
  await page.getByTestId("entry-dialog").getByRole("textbox").fill("todo.md");
  await page.getByTestId("entry-ok").click();
  await expect(page.getByTestId("tree-todo.md")).toBeVisible();
  await expect(page.getByTestId("tab-todo.md")).toBeVisible();
  await page.getByTestId("tree-todo.md").click({ button: "right" });
  await page.getByRole("menuitem", { name: "ลบ" }).click();
  await expect(page.getByTestId("tree-todo.md")).toHaveCount(0);
  await expect(page.getByTestId("tab-todo.md")).toHaveCount(0);
  await page.screenshot({ path: "e2e/screens/l1-deleted-undo-1280-dark.png" });
  await page.getByTestId("notice-action").click();
  await expect(page.getByTestId("tree-todo.md")).toBeVisible();
  // a bad name says why and keeps the box open
  await page.getByTestId("tree-todo.md").click({ button: "right" });
  await page.getByRole("menuitem", { name: "เปลี่ยนชื่อ" }).click();
  await page.getByTestId("entry-dialog").getByRole("textbox").fill("a|b");
  await page.getByTestId("entry-ok").click();
  await expect(page.getByTestId("notice")).toContainText("ห้ามมี");
  await expect(page.getByTestId("entry-dialog")).toBeVisible();
});

test("with no folder open, Open a folder takes a path or a recent folder", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&scene=no-project");
  await page.getByTestId("open-folder").click();
  await expect(page.getByTestId("open-folder-ok")).toBeDisabled();
  await page.screenshot({ path: "e2e/screens/l1-open-folder-1280-dark.png" });
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("open-folder-dialog")).toHaveCount(0);
  await page.getByTestId("open-folder").click();
  await page.getByTestId("open-folder-dialog").getByRole("textbox").fill("/demo/order-service");
  await page.getByTestId("open-folder-ok").click();
  await expect(page.getByTestId("crumb-project")).toHaveText("order-service");
});
