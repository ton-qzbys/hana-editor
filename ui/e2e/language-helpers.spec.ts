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
  await expect(page.getByTestId("helper-html")).toContainText("กำลังดาวน์โหลด");
  await expect(page.getByTestId("helper-zip")).toHaveCount(0);
  await expect(page.getByTestId("java-helper-version")).toContainText("1.64.0");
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
  await expect(page.getByTestId("helper-message")).toContainText("ไม่ใช่ตัวช่วยภาษา");
  await page.getByTestId("helper-zip-path").fill("C:/x/other.tar.gz");
  await page.getByTestId("helper-zip-install").click();
  await expect(page.getByTestId("helper-zip-anyway")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/l3-helpers-hash-1280-dark.png" });
  await page.getByTestId("helper-zip-anyway").click();
  await expect(page.getByTestId("helper-message")).toContainText("ติดตั้งแล้ว");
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

test("Shift F12 usages can be moved to the bottom panel and a click opens the line", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("Shift+F12");
  await page.getByTestId("peek-panel").click();
  await expect(page.getByTestId("usages-count")).toBeVisible();
  const rows = page.getByTestId("usage-row");
  expect(await rows.count()).toBeGreaterThan(1);
  await page.screenshot({ path: "e2e/screens/l3-usages-1280-dark.png" });
  await rows.nth(1).click();
  await expect(page.getByTestId("status-cursor")).toBeVisible();
});

// B1 code navigation: a note instead of nothing, Ctrl link, hover card, peek of usages
test("F12 while the Java helper loads says why at the cursor instead of doing nothing", async ({ page }) => {
  await openController(page, "&scene=java-loading");
  await cursorInOrderService(page);
  await page.keyboard.press("F12");
  const note = page.getByTestId("nav-note");
  await expect(note).toBeVisible();
  await expect(note).toContainText("60%");
  await page.screenshot({ path: "e2e/screens/b1-why-not-ready-1280-dark.png" });
  await page.keyboard.press("a");
  await expect(note).toHaveCount(0);
});

test("Ctrl held over a name underlines it as a link and a Ctrl click goes to the source", async ({ page }) => {
  await openController(page);
  await expect(page.getByTestId("code-lens").first()).toBeVisible(); // the lens lines are in, so nothing moves under the pointer
  const word = page.locator(".cm-line", { hasText: "private final OrderService orderService;" }).getByText("OrderService").first();
  await word.hover();
  await page.keyboard.down("Control");
  await word.hover({ position: { x: 10, y: 5 } });
  await expect(page.locator(".cm-nav-link")).toHaveCount(1);
  await page.screenshot({ path: "e2e/screens/b1-ctrl-link-1280-dark.png" });
  await word.click({ modifiers: ["Control"], position: { x: 10, y: 5 } });
  await page.keyboard.up("Control");
  await expect(page.getByTestId("tab-OrderService.java")).toHaveAttribute("aria-current", "true");
});

test("hovering a name shows the card with the two ways on", async ({ page }) => {
  await openController(page);
  await expect(page.getByTestId("code-lens").first()).toBeVisible(); // the lens lines are in, so nothing moves under the pointer
  await page.locator(".cm-line", { hasText: "private final OrderService orderService;" }).getByText("orderService").first().hover();
  const card = page.getByTestId("hover-card");
  await expect(card).toBeVisible();
  await expect(card.getByTestId("hover-definition")).toContainText("F12");
  await expect(card.getByTestId("hover-usages")).toContainText("Shift");
  await page.screenshot({ path: "e2e/screens/b1-hover-card-1280-dark.png" });
});

test("Shift F12 shows who uses the name as a peek under the line; arrows choose, Esc closes, Enter opens", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("Shift+F12");
  const peek = page.getByTestId("peek");
  await expect(peek).toBeVisible();
  expect(await page.getByTestId("peek-row").count()).toBeGreaterThan(1);
  await page.screenshot({ path: "e2e/screens/b1-usages-peek-1280-dark.png" });
  await page.keyboard.press("ArrowDown");
  await expect(page.getByTestId("peek-row").nth(1)).toHaveClass(/sel/);
  await page.keyboard.press("Escape");
  await expect(peek).toHaveCount(0);
  await page.keyboard.press("Shift+F12");
  await page.getByTestId("peek-panel").click();
  await expect(page.getByTestId("usages-count")).toBeVisible();
});

test("breadcrumbs show where the cursor is in the file and a click lists the neighbours", async ({ page }) => {
  await openController(page);
  await page.locator(".cm-line", { hasText: "return orderService.findById(id)" }).click();
  const crumbs = page.getByTestId("crumb-symbol");
  await expect(crumbs.first()).toContainText("OrderController");
  await expect(crumbs.nth(1)).toContainText("get");
  await crumbs.nth(1).click();
  await expect(page.getByTestId("crumb-menu")).toContainText("create");
  await page.screenshot({ path: "e2e/screens/b1-breadcrumbs-1280-dark.png" });
  await page.getByTestId("crumb-menu").getByText("create").click();
  await expect(page.getByTestId("status-cursor")).toContainText("25");
});

test("a code lens above each method shows how many places use it", async ({ page }) => {
  await openController(page);
  await expect(page.getByTestId("code-lens").first()).toBeVisible();
  await expect(page.getByTestId("lens-usages").first()).toContainText("จุดที่ใช้");
  await page.screenshot({ path: "e2e/screens/b1-code-lens-1280-dark.png" });
  await page.getByTestId("lens-usages").first().click();
  await expect(page.getByTestId("peek")).toBeVisible();
});

test("a light bulb on a line with a problem offers the quick fix and applies it as one change", async ({ page }) => {
  await openController(page);
  await page.locator(".cm-line", { hasText: "public ResponseEntity<OrderDto> create(" }).click();
  await expect(page.getByTestId("quickfix-bulb").last()).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b1-quick-fix-bulb-1280-dark.png" });
  await page.keyboard.press("Alt+Enter");
  const item = page.getByTestId("nav-menu-item").first();
  await expect(item).toContainText("Import java.util.List");
  await page.screenshot({ path: "e2e/screens/b1-quick-fix-menu-1280-dark.png" });
  await item.click();
  await expect(page.locator(".cm-content")).toContainText("import java.util.List;");
});

test("the call hierarchy opens in the bottom panel and goes one level deeper on a click", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("Shift+Alt+h");
  await expect(page.getByTestId("hier-incoming")).toBeVisible();
  await expect(page.getByTestId("hier-row").first()).toBeVisible();
  await expect(page.getByTestId("hier-row").nth(1)).toContainText("OrderController.create");
  await page.getByTestId("hier-row").nth(1).getByRole("button").first().click(); // open the next level
  await expect(page.getByTestId("bottom-panel")).toContainText("ไม่มีรายการ"); // the mock has no deeper level
  await page.screenshot({ path: "e2e/screens/b1-hierarchy-1280-dark.png" });
});

test("Ctrl F12 on an injected variable lands on its implementation (one result opens it)", async ({ page }) => {
  await openController(page);
  await cursorInOrderService(page);
  await page.keyboard.press("Control+F12");
  await expect(page.getByTestId("tab-OrderService.java")).toHaveAttribute("aria-current", "true");
});
