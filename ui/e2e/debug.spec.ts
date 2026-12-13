import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// Lane B5: Debug. Breakpoints in the gutter (click, right click for a condition or a log message), the toolbar, Variables / Watch /
// Call stack in the sidebar, inline values after the lines, the Debug console, the status bar. The browser mock plays a program
// stopped inside OrderService.create. Screenshots (dark, 1280) go to e2e/screens/ (gitignored) for the PR.
mkdirSync("e2e/screens", { recursive: true });
const SERVICE = "src/main/java/com/acme/order/service/OrderService.java";

async function openService(page: Page, lang = "th") {
  await page.goto(`/?theme=dark&lang=${lang}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of ["src", "src/main", "src/main/java", "src/main/java/com", "src/main/java/com/acme", "src/main/java/com/acme/order", "src/main/java/com/acme/order/service"]) await page.click(`[data-testid="tree-${d}"]`);
  await page.click(`[data-testid="tree-${SERVICE}"]`);
  await page.waitForSelector(".cm-content");
}

/** A click in the Breakpoint gutter (the first one) at the height of a 1-based line. */
async function gutter(page: Page, line: number, button: "left" | "right" = "left") {
  const g = (await page.locator(".cm-bp-gutter").boundingBox())!;
  const l = (await page.locator(".cm-line").nth(line - 1).boundingBox())!;
  await page.mouse.click(g.x + g.width / 2, l.y + l.height / 2, { button });
}

test("a click in the gutter sets a Breakpoint and a second click removes it; the list in the sidebar follows", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openService(page);
  await gutter(page, 15);
  await expect(page.getByTestId("breakpoint")).toHaveCount(1);
  await page.getByTestId("rail-run").click();
  await expect(page.getByTestId("bp-OrderService.java-15")).toBeVisible();
  await gutter(page, 15);
  await expect(page.getByTestId("breakpoint")).toHaveCount(0);
  await expect(page.getByTestId("bp-empty")).toBeVisible();
  expect(errors).toEqual([]);
});

test("a right click gives a condition or a log message, and the sidebar says it", async ({ page }) => {
  await openService(page);
  await gutter(page, 15, "right");
  await expect(page.getByTestId("bp-editor")).toBeVisible();
  await page.getByTestId("bp-condition").fill("total > 50");
  await page.getByTestId("bp-save").click();
  await expect(page.getByTestId("bp-editor")).toHaveCount(0);
  await expect(page.locator(".cm-bp.cond")).toHaveCount(1);
  await page.getByTestId("rail-run").click();
  await expect(page.getByTestId("bp-list")).toContainText("เมื่อ total > 50");
  await page.screenshot({ path: "e2e/screens/b5-1-breakpoint-box-1280-dark.png" });
});

test("Debug stops at the Breakpoint: line, arrow, values after the lines, Variables, Call stack, status bar and toolbar", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openService(page);
  await gutter(page, 15);
  await page.getByTestId("rail-run").click();
  await page.getByTestId("debug-order-service").click();
  await expect(page.getByTestId("debug-toolbar")).toBeVisible();
  await expect(page.getByTestId("debug-continue")).toBeDisabled();
  await expect(page.getByTestId("status-debug")).toContainText("Debug · หยุดที่ OrderService.java:15");
  await expect(page.getByTestId("debug-line")).toContainText("var order");
  await expect(page.getByTestId("debug-arrow").or(page.getByTestId("breakpoint"))).toHaveCount(1);
  // the values of the lines already run are written after them
  await expect(page.getByTestId("debug-inline").first()).toContainText("lines = ArrayList size=2");
  await expect(page.getByTestId("debug-panel")).toContainText("Variables");
  await expect(page.getByTestId("var-cmd")).toBeVisible();
  await expect(page.getByTestId("var-total")).toContainText("59.80");
  // a value with parts opens
  await page.getByTestId("var-cmd").getByRole("button").click();
  await expect(page.getByTestId("var-customerId")).toContainText("7");
  // the Call stack folds the framework frames into one line
  await expect(page.getByTestId("frames-hidden")).toContainText("5 เฟรมของ framework");
  await expect(page.getByTestId("frame-1")).toContainText("OrderService.create");
  await page.getByTestId("frame-2").click();
  await expect(page.getByTestId("tab-OrderController.java")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b5-2-paused-1280-dark.png" });
  expect(errors).toEqual([]);
});

test("Step over walks the statements, Continue lets the program run on and its output reaches the Debug console", async ({ page }) => {
  await openService(page);
  await gutter(page, 11);
  await page.getByTestId("rail-run").click();
  await page.getByTestId("debug-order-service").click();
  await expect(page.getByTestId("status-debug")).toContainText("OrderService.java:11");
  await page.getByTestId("debug-step-over").click();
  await expect(page.getByTestId("status-debug")).toContainText("OrderService.java:14");
  await expect(page.getByTestId("var-lines")).toBeVisible();
  await page.getByTestId("debug-step-over").click();
  await expect(page.getByTestId("var-total")).toBeVisible();
  // Watch and the console ask for values while stopped
  await page.getByTestId("watch-input").fill("total");
  await page.getByTestId("watch-input").press("Enter");
  await expect(page.getByTestId("watch-total")).toContainText("59.80");
  await expect(page.getByTestId("bottom-panel")).toBeVisible();
  await page.getByTestId("console-input").fill("cmd.customerId()");
  await page.getByTestId("console-input").press("Enter");
  await expect(page.getByTestId("debug-console")).toContainText("7");
  await page.screenshot({ path: "e2e/screens/b5-3-watch-console-1280-dark.png" });
  await page.getByTestId("debug-continue").click();
  await expect(page.getByTestId("debug-console")).toContainText("Order 42 created for customer 7");
  // no other Breakpoint: the service keeps running (Pause is offered); Stop ends it
  await expect(page.getByTestId("status-debug")).toContainText("Debug · กำลังรัน");
  await expect(page.getByTestId("debug-pause")).toBeVisible();
  await page.getByTestId("debug-stop").click();
  await expect(page.getByTestId("status-debug")).toContainText("Debug · จบแล้ว");
  await expect(page.getByTestId("debug-toolbar")).toHaveCount(0);
  await expect(page.getByTestId("console-off")).toBeVisible();
});

test("Stop ends a running session and F9 / F5 work from the keyboard", async ({ page }) => {
  await openService(page);
  await page.locator(".cm-line", { hasText: "var order" }).click();
  await page.keyboard.press("F9");
  await expect(page.getByTestId("breakpoint")).toHaveCount(1);
  await page.getByTestId("rail-run").click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("F5");
  await expect(page.getByTestId("status-debug")).toContainText("OrderService.java:15");
  await page.keyboard.press("F10");
  await expect(page.getByTestId("status-debug")).toContainText("OrderService.java:16");
  await page.getByTestId("debug-stop").click();
  await expect(page.getByTestId("status-debug")).toContainText("Debug · จบแล้ว");
});

test("English words and no accessibility violation on the paused screen", async ({ page }) => {
  await openService(page, "en");
  await gutter(page, 15);
  await page.getByTestId("rail-run").click();
  await page.getByTestId("debug-order-service").click();
  await expect(page.getByTestId("status-debug")).toContainText("Debug · stopped at OrderService.java:15");
  await expect(page.getByTestId("frames-hidden")).toContainText("5 frames of the framework");
  // the code area itself (its theme colours, its scroller) is checked by the editor specs; this is the Debug frame around it
  const bad = (await new AxeBuilder({ page }).exclude(".cm-editor").analyze()).violations.filter((v) => v.impact === "serious" || v.impact === "critical");
  expect(bad.map((v) => v.id)).toEqual([]);
  await page.screenshot({ path: "e2e/screens/b5-4-paused-en-1280-dark.png" });
});
