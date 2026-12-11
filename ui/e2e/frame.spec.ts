import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// The app frame on the browser mock: title bar, rail, sidebar tree, tabs, code area, bottom + right panels, status bar, Settings.
// Screenshots (dark, 1280) go to e2e/screens/ (gitignored) for the PR; they are not baselines yet (the look is still the scaffold).
mkdirSync("e2e/screens", { recursive: true });

const API_DIRS = ["src", "src/main", "src/main/java", "src/main/java/com", "src/main/java/com/acme", "src/main/java/com/acme/order", "src/main/java/com/acme/order/api"];
async function openController(page: Page) {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of API_DIRS) await page.click(`[data-testid="tree-${d}"]`);
  await page.click('[data-testid="tree-src/main/java/com/acme/order/api/OrderController.java"]');
  await page.waitForSelector(".cm-content");
}

test("the frame shows the demo project, opens a Java file and keeps the window from scrolling", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openController(page);
  await expect(page.getByTestId("crumb-project")).toHaveText("order-service");
  await expect(page.getByTestId("tab-OrderController.java")).toBeVisible();
  await expect(page.locator(".cm-content")).toContainText("public class OrderController");
  await expect(page.getByTestId("status-branch")).toContainText("feature/ORD-412-create-order");
  await expect(page.getByTestId("status-java")).toContainText("Java 17 (Temurin)");
  await expect(page.getByTestId("status-cursor")).toContainText("1");
  const scrolls = await page.evaluate(() => [document.documentElement, document.body].map((e) => e.scrollHeight > e.clientHeight));
  expect(scrolls).toEqual([false, false]);
  await page.screenshot({ path: "e2e/screens/1-editor-1280-dark.png" });
  expect(errors).toEqual([]);
});

test("typing marks the tab unsaved, tabs switch and close", async ({ page }) => {
  await openController(page);
  await page.click('[data-testid="tree-build.gradle"]');
  await expect(page.locator(".cm-content")).toContainText("toolchain");
  await page.click('[data-testid="tab-OrderController.java"]');
  await page.locator(".cm-content").click();
  await page.keyboard.type("// hi");
  await expect(page.getByTestId("tab-OrderController.java").locator(".dot")).toBeVisible();
  await page.getByRole("button", { name: /ปิดแท็บ build.gradle/ }).click();
  await expect(page.getByTestId("tab-build.gradle")).toHaveCount(0);
});

test("the bottom and right panels open, and Ctrl J toggles the bottom one", async ({ page }) => {
  await openController(page);
  await page.keyboard.press("Control+j");
  await expect(page.getByTestId("bottom-panel")).toBeVisible();
  await page.click('[data-testid="rail-ai"]');
  await expect(page.getByTestId("right-panel")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/2-panels-1280-dark.png" });
  await page.keyboard.press("Control+j");
  await expect(page.getByTestId("bottom-panel")).toHaveCount(0);
});

test("Settings: language switches to English and the words follow", async ({ page }) => {
  await page.goto("/?theme=dark");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await expect(page.getByTestId("settings-page")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/3-settings-1280-dark.png" });
  await page.getByTestId("setting-language").getByRole("radio", { name: "English" }).click();
  await page.waitForLoadState("load");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await expect(page.getByRole("heading", { name: "General" })).toBeVisible();
});

test("no accessibility violations on the editor frame", async ({ page }) => {
  await openController(page);
  const r = await new AxeBuilder({ page })
    .disableRules(["color-contrast"]) // contrast of the new frame is judged by eye with the dark mock (taste), not by axe
    // CodeMirror's own scroller: the code content inside it takes the keyboard
    .exclude(".cm-scroller")
    .analyze();
  expect(r.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`)).toEqual([]);
});

test("the Java chip opens the one-Java card, warns about the outside terminal and changes the project's Java", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="status-java"]');
  await expect(page.getByTestId("status-java")).toContainText("Java 17 (Temurin)");
  await page.getByTestId("status-java").click();
  const card = page.getByTestId("java-card");
  await expect(card).toContainText("Java ที่โปรเจกต์นี้ใช้");
  await expect(page.getByTestId("java-use-terminal")).toContainText("ตรง");
  await expect(page.getByTestId("java-outside-warning")).toContainText("Java 11");
  await page.screenshot({ path: "e2e/screens/3-java-card-1280-dark.png" });
  await page.getByTestId("java-change").click();
  await expect(page.getByTestId("java-pick")).toContainText("Oracle");
  await page.getByTestId("java-pick-21").click();
  await expect(page.getByTestId("status-java")).toContainText("Java 21");
  await page.getByTestId("status-java").click();
  await page.getByTestId("java-change").click();
  await page.getByTestId("java-pick-17").click();
  await page.keyboard.press("Escape");
  await expect(card).toHaveCount(0);
});

test("Run lists the services, picks profiles, runs one with its log and port in the status bar, and stops it", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.getByTestId("rail-run").click();
  await expect(page.getByTestId("service-list")).toContainText("order-service");
  await page.getByTestId("profile-order-service").click();
  await page.getByTestId("profile-opt-sit").click();
  await expect(page.getByTestId("profile-pop")).toContainText("application-*.properties");
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("profile-pop")).toHaveCount(0);
  await expect(page.getByTestId("profile-order-service")).toContainText("sit");
  await page.getByTestId("start-order-service").click();
  await expect(page.getByTestId("run-log")).toContainText("Tomcat started on port 8081");
  await expect(page.getByTestId("status-run-order-service")).toContainText("order-service :8081");
  await expect(page.getByTestId("run-log").locator(".l.warn")).toHaveCount(1);
  await page.screenshot({ path: "e2e/screens/4-run-1280-dark.png" });
  await page.getByTestId("log-stop").click();
  await expect(page.getByTestId("run-log")).toContainText("จบแล้ว");
  await expect(page.getByTestId("status-run-order-service")).toHaveCount(0);
});

test("Tests: the gutter runs a class, the Test tab shows the failure with expected and actual, and reruns only the failed one", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  for (const d of ["src", "src/test", "src/test/java", "src/test/java/com", "src/test/java/com/acme", "src/test/java/com/acme/order", "src/test/java/com/acme/order/api"]) await page.click(`[data-testid="tree-${d}"]`);
  await page.click('[data-testid="tree-src/test/java/com/acme/order/api/OrderControllerTest.java"]');
  await page.waitForSelector(".cm-content");
  await expect(page.getByTestId("test-mark")).toHaveCount(4); // the class and three methods
  await page.getByTestId("test-mark").first().click();
  await expect(page.getByTestId("test-summary")).toContainText("2 ผ่าน");
  await expect(page.getByTestId("test-summary")).toContainText("1 ไม่ผ่าน");
  await page.getByTestId("test-create_returns201").click();
  await expect(page.getByTestId("test-detail")).toContainText("201 Created");
  await expect(page.getByTestId("test-detail")).toContainText("200 OK");
  await expect(page.locator(".cm-test-mark.failed")).toHaveCount(2);
  await expect(page.locator(".cm-test-mark.passed")).toHaveCount(2);
  await page.screenshot({ path: "e2e/screens/4c-tests-1280-dark.png" });
  await page.getByTestId("test-rerun-detail").click();
  await expect(page.getByTestId("test-summary")).toContainText("1 ผ่าน");
  await expect(page.getByTestId("test-summary")).not.toContainText("ไม่ผ่าน");
});
