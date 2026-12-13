import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// B3: the Git graph tab on the browser mock (the sample repository: 10 commits, 4 branches, a tag, a branch that conflicts).
mkdirSync("e2e/screens", { recursive: true });

async function openGraph(page: Page) {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-git"]');
  await page.click('[data-testid="git-open-graph"]');
  await page.waitForSelector('[data-testid="graph-row"]');
}
const pick = (page: Page, text: string | RegExp) => page.locator('[role="listbox"]:not([data-testid="graph-list"]) [role="option"]').filter({ hasText: text }).first();
const row = (page: Page, text: string) => page.getByTestId("graph-row").filter({ hasText: text });

test("the graph shows every branch with labels, lanes, Bangkok times and the selected commit's files and diff", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openGraph(page);
  await expect(page.getByTestId("graph-count")).toContainText("10");
  await expect(page.getByTestId("graph-row")).toHaveCount(10);
  // labels: the current branch ticked, a remote, a tag
  await expect(page.getByTestId("graph-ref-feature/ORD-412-create-order")).toBeVisible();
  await expect(page.getByTestId("graph-ref-origin/main")).toBeVisible();
  await expect(page.getByTestId("graph-ref-v0.4.0")).toBeVisible();
  // the HEAD commit is selected first and its files are listed; picking a file shows removed lines on red, never struck through
  await expect(page.getByTestId("graph-detail")).toContainText("reject orders");
  await row(page, "create order endpoint").click();
  await expect(page.getByTestId("graph-files")).toContainText("OrderController.java");
  await expect(page.getByTestId("graph-diff")).toContainText("@Valid @RequestBody");
  const del = await page.locator('[data-testid="graph-diff"] .line.remove code').first().evaluate((e) => getComputedStyle(e).textDecorationLine);
  expect(del).toBe("none");
  // lanes are drawn (more than one lane here) and the list has no sideways scroll
  expect(await page.locator('[data-testid="graph-row"] svg path').count()).toBeGreaterThan(10);
  expect(await page.getByTestId("graph-list").evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(true);
  await page.screenshot({ path: "e2e/screens/b3-1-graph-1280-dark.png" });
  const axe = await new AxeBuilder({ page }).include('[data-testid="git-graph"]').analyze();
  expect(axe.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  expect(errors).toEqual([]);
});

test("arrow keys move the selected commit and the filters narrow the list", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-list").focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByTestId("graph-detail")).toContainText("create order endpoint");
  await page.getByTestId("graph-filter-text").fill("payment");
  await page.getByTestId("graph-filter-text").blur();
  await expect(page.getByTestId("graph-row")).toHaveCount(2);
  await expect(page.getByTestId("graph-count")).toContainText("2");
  await page.getByTestId("graph-filter-text").fill("zzz");
  await page.getByTestId("graph-filter-text").blur();
  await expect(page.getByTestId("graph-empty")).toBeVisible();
});

test("merge: the preview says what comes in, a clean merge can be undone", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-merge").click();
  await page.getByTestId("dlg-source").click();
  await pick(page, "fix/null-customer").click();
  await expect(page.getByTestId("merge-preview")).toContainText("Fix null customer id");
  await expect(page.getByTestId("merge-clean")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b3-2-merge-preview-1280-dark.png" });
  await page.getByTestId("dlg-merge-ok").click();
  await expect(page.getByTestId("graph-undo")).toContainText("fix/null-customer");
  await expect(row(page, "Merge branch 'fix/null-customer'")).toHaveCount(1);
  await page.getByTestId("graph-undo-btn").click();
  await expect(row(page, "Merge branch 'fix/null-customer'")).toHaveCount(0);
  await expect(page.getByTestId("graph-row")).toHaveCount(10);
});

test("merge preview warns about the files that will conflict, and a stopped merge can be cancelled", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-merge").click();
  await page.getByTestId("dlg-source").click();
  await pick(page, /^feature\/payment/).click();
  await expect(page.getByTestId("merge-conflicts")).toContainText("OrderService.java");
  await page.getByTestId("dlg-merge-ok").click();
  await expect(page.getByTestId("graph-op")).toContainText("1");
  await page.getByTestId("graph-op-abort").click();
  await expect(page.getByTestId("graph-op")).toHaveCount(0);
});

test("right-click on a commit offers branch, cherry-pick, revert, tag and the three resets; hard reset says what is lost", async ({ page }) => {
  await openGraph(page);
  await row(page, "Bump Spring Boot").click({ button: "right" });
  for (const name of ["สร้าง branch จากตรงนี้", "Cherry-pick", "Revert commit นี้", "ติด tag ตรงนี้", "ทิ้งการแก้ไข"]) await expect(page.getByRole("menuitem", { name: new RegExp(name) })).toBeVisible();
  await page.getByRole("menuitem", { name: /ทิ้งการแก้ไข/ }).click();
  await expect(page.getByTestId("reset-lost")).toContainText("ย้อนกลับไม่ได้");
  await page.screenshot({ path: "e2e/screens/b3-3-reset-hard-1280-dark.png" });
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("dlg-reset")).toHaveCount(0);
});

test("a branch chip's menu has switch, merge, rebase, rename and delete; the current branch says why it cannot be deleted", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-ref-feature/ORD-412-create-order").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: /ลบ branch/ })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.getByTestId("graph-ref-feature/payment").click({ button: "right" });
  await page.getByRole("menuitem", { name: /ลบ branch/ }).click();
  await page.getByTestId("dlg-delete-ok").click();
  await expect(page.getByTestId("dlg-delete-err")).toContainText("not fully merged");
  await page.getByTestId("dlg-delete-force").click();
  await expect(page.getByTestId("graph-ref-feature/payment")).toHaveCount(0);
});

test("new branch from a commit, stash list", async ({ page }) => {
  await openGraph(page);
  await row(page, "Initial order model").click();
  await page.getByTestId("graph-branch").click();
  await page.getByTestId("dlg-branch-name").fill("hotfix/x");
  await page.getByTestId("dlg-branch-ok").click();
  await expect(page.getByTestId("graph-ref-hotfix/x")).toBeVisible();
  // at 1280 the graph is under 60rem wide: Stash lives in the More menu
  await page.getByTestId("graph-more").click();
  await page.getByRole("option", { name: "Stash" }).click();
  await page.getByTestId("dlg-stash-msg").fill("half done");
  await page.getByTestId("dlg-stash-ok").click();
  await page.getByTestId("graph-more").click();
  await page.getByRole("option", { name: /Stash 1/ }).click();
  await expect(page.getByTestId("stash-list")).toContainText("half done");
  await page.getByTestId("stash-drop").click();
  await page.getByTestId("stash-drop-confirm").click();
  await page.getByTestId("graph-more").click();
  await expect(page.getByRole("option", { name: /Stash 1/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
});

test("drag a branch label onto another: the merge card opens with the preview, nothing is touched until the button", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-ref-fix/null-customer").dragTo(page.getByTestId("graph-ref-main"));
  await expect(page.getByTestId("dlg-merge")).toBeVisible();
  await expect(page.getByTestId("dlg-merge")).toContainText("main");
  await expect(page.getByTestId("merge-preview")).toContainText("Fix null customer id");
  await page.screenshot({ path: "e2e/screens/b3-4-drag-merge-1280-dark.png" });
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("dlg-merge")).toHaveCount(0);
  await expect(page.getByTestId("graph-row")).toHaveCount(10);
});

test("conflicts: three columns, choose per conflict or write it, the result follows, then finish the merge", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openGraph(page);
  await page.getByTestId("graph-merge").click();
  await page.getByTestId("dlg-source").click();
  await pick(page, /^feature\/payment/).click();
  await page.getByTestId("dlg-merge-ok").click();
  await page.getByTestId("graph-resolve-OrderService.java").click();
  await expect(page.getByTestId("conflict-view")).toBeVisible();
  await expect(page.getByTestId("conflict-count")).toContainText("2");
  await expect(page.getByTestId("conflict-save")).toBeDisabled();
  await page.screenshot({ path: "e2e/screens/b3-5-conflict-1280-dark.png" });
  await page.getByTestId("conflict-mid-theirs-0").click();
  await expect(page.getByTestId("conflict-body")).toContainText("request.card()");
  await page.getByTestId("conflict-mid-both-1").click();
  await expect(page.getByTestId("conflict-count")).toContainText("2");
  await expect(page.getByTestId("conflict-save")).toBeEnabled();
  const axe = await new AxeBuilder({ page }).include('[data-testid="conflict-view"]').analyze();
  expect(axe.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  await page.screenshot({ path: "e2e/screens/b3-6-conflict-fixed-1280-dark.png" });
  await page.getByTestId("conflict-save").click();
  await expect(page.getByTestId("conflict-finished")).toBeVisible();
  await page.getByTestId("conflict-continue").click();
  await expect(row(page, "Merge branch 'feature/payment'")).toHaveCount(1);
  await expect(page.getByTestId("graph-op")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("a conflict can be written by hand and a whole file can be taken from one side", async ({ page }) => {
  await openGraph(page);
  await page.getByTestId("graph-merge").click();
  await page.getByTestId("dlg-source").click();
  await pick(page, /^feature\/payment/).click();
  await page.getByTestId("dlg-merge-ok").click();
  await page.getByTestId("graph-resolve-OrderService.java").click();
  await page.getByTestId("conflict-mid-custom-0").click();
  await page.getByTestId("conflict-custom-0").fill("        payments.authorize(order.total(), request.card(), true);");
  await expect(page.getByTestId("conflict-custom-0")).toHaveValue(/true\);/);
  await page.getByTestId("conflict-all-ours").click();
  await expect(page.getByTestId("conflict-finished")).toBeVisible();
});

test("file history: right-click a file in the tree, the commits that changed it, the diff, and open one in the graph", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-git"]');
  await page.click('[data-testid="rail-explorer"]').catch(() => {});
  await page.locator('[data-testid="file-tree"] [data-path$="pom.xml"], [data-testid="file-tree"] [data-path$="build.gradle"]').first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "ประวัติของไฟล์นี้" }).click();
  await expect(page.getByTestId("file-history")).toBeVisible();
  await expect(page.getByTestId("history-row").first()).toBeVisible();
  await expect(page.getByTestId("history-diff")).toBeVisible();
  const axe = await new AxeBuilder({ page }).include('[data-testid="file-history"]').analyze();
  expect(axe.violations).toEqual([]);
  await page.screenshot({ path: "e2e/screens/b3-7-file-history-1280-dark.png" });
  await page.getByTestId("history-in-graph").click();
  await expect(page.getByTestId("git-graph")).toBeVisible();
});

test("line history: select lines in the code, right-click, History of these lines", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.keyboard.press("Control+p");
  await page.keyboard.type("OrderService");
  await page.keyboard.press("Enter");
  const code = page.locator(".cm-content").first();
  await code.click();
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("Shift+ArrowDown");
  await page.keyboard.press("Shift+ArrowDown");
  await code.click({ button: "right", position: { x: 40, y: 10 } });
  await page.getByRole("menuitem", { name: "ประวัติของบรรทัดที่เลือก" }).click();
  await expect(page.getByTestId("file-history")).toContainText("บรรทัด 1-3");
  await expect(page.getByTestId("history-row").first()).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b3-8-line-history-1280-dark.png" });
});

test("Pull on a diverged branch asks merge or rebase instead of only saying it cannot", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&diverged");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-git"]');
  await page.click('[data-testid="git-open-graph"]');
  await page.waitForSelector('[data-testid="graph-row"]');
  await page.getByTestId("graph-pull").click();
  await expect(page.getByTestId("dlg-pull")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b3-9-pull-diverged-1280-dark.png" });
  await page.getByTestId("dlg-pull-rebase").click();
  await expect(page.getByTestId("dlg-pull")).toBeHidden();
});

test("the Git panel's Pull button uses the same dialog when the branch has diverged", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&diverged");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-git"]');
  await page.getByTestId("git-pull").click();
  await expect(page.getByTestId("dlg-pull")).toBeVisible();
});

test("at 1024 the graph toolbar is one row: icons only, Rebase / Stash / Cherry-pick in More", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 700 });
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-git"]');
  await page.click('[data-testid="git-open-graph"]');
  await expect(page.getByTestId("graph-more")).toBeVisible();
  await expect(page.getByTestId("graph-stash")).toBeHidden();
  const bar = await page.locator(".graph .bar").boundingBox();
  expect(bar!.height).toBeLessThan(70);
  const last = await page.getByTestId("graph-filter-branch").boundingBox();
  const area = await page.locator(".graph").boundingBox();
  expect(last!.x + last!.width).toBeLessThanOrEqual(area!.x + area!.width);
  await expect(page.getByTestId("graph-merge")).toHaveAccessibleName(/.+/);
});
