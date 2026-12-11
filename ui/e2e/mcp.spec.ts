import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// Settings › AI › AI over MCP (lane L7) on the browser mock. Screenshots (dark, 1280) go to e2e/screens/ for the PR.
mkdirSync("e2e/screens", { recursive: true });

async function openCard(page: import("@playwright/test").Page, lang = "th") {
  await page.goto(`/?theme=dark&lang=${lang}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-ai"]');
  await page.waitForSelector('[data-testid="settings-mcp"]');
}

test("off by default; on shows address and key, copy settings is greyed with a reason until then", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openCard(page);
  await expect(page.getByTestId("mcp-switch")).toHaveAttribute("aria-checked", "false");
  await expect(page.getByTestId("mcp-address")).toHaveCount(0);
  await expect(page.getByTestId("mcp-copy-settings")).toBeDisabled();
  await expect(page.getByTestId("settings-mcp")).toContainText("เปิด ให้ AI ดูสถานะของ Hana Editor ก่อน");
  await page.screenshot({ path: "e2e/screens/7-mcp-off-1280-dark.png" });
  await page.getByTestId("mcp-switch").click();
  await expect(page.getByTestId("mcp-switch")).toHaveAttribute("aria-checked", "true");
  await expect(page.getByTestId("mcp-address")).toHaveText("http://127.0.0.1:47645/mcp");
  await expect(page.getByTestId("mcp-key")).toContainText("hek_");
  await expect(page.getByTestId("mcp-key")).not.toContainText("0123456789abcdef");
  await page.getByTestId("mcp-key-show").click();
  await expect(page.getByTestId("mcp-key")).toContainText("0123456789abcdef");
  await expect(page.getByTestId("mcp-copy-settings")).toBeEnabled();
  await expect(page.getByTestId("mcp-log-row")).toHaveCount(2);
  await page.screenshot({ path: "e2e/screens/7-mcp-on-1280-dark.png" });
  expect(errors).toEqual([]);
});

test("the switch for runs and tests is its own setting, and the English words are natural", async ({ page }) => {
  await openCard(page, "en");
  await expect(page.getByTestId("settings-mcp")).toContainText("Let AI start runs and tests");
  await expect(page.getByTestId("mcp-allow")).toHaveAttribute("aria-checked", "false");
  await page.getByTestId("mcp-allow").click();
  await expect(page.getByTestId("mcp-allow")).toHaveAttribute("aria-checked", "true");
  await page.reload();
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-ai"]');
  await expect(page.getByTestId("mcp-allow")).toHaveAttribute("aria-checked", "true");
});

test("the card has no accessibility violations", async ({ page }) => {
  await openCard(page);
  await page.getByTestId("mcp-switch").click();
  await page.waitForSelector('[data-testid="mcp-key"]');
  const r = await new AxeBuilder({ page }).include('[data-testid="settings-mcp"]').analyze();
  expect(r.violations.map((v) => v.id)).toEqual([]);
});
