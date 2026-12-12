import { expect, test, type Page } from "@playwright/test";

/** Report a problem with the browser mock and a FAKE endpoint (the page's POST is answered here; nothing leaves the machine). */
async function open(page: Page, status = 201) {
  const seen: { key: string | undefined; body: string }[] = [];
  await page.route("**/api/report", async (route) => {
    const req = route.request();
    seen.push({ key: req.headers()["x-hana-report-key"], body: req.postData() ?? "" });
    await route.fulfill({ status, contentType: "application/json", body: status === 201 ? '{"id":"x"}' : "{}" });
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/?lang=en");
  await page.getByTestId("titlebar").waitFor();
  return seen;
}

test("the flag opens the dialog, Send posts wire v1 to the fake endpoint and says sent", async ({ page }) => {
  const seen = await open(page);
  await page.getByTestId("report-flag").click();
  await expect(page.getByTestId("report")).toBeVisible();
  await expect(page.getByTestId("report-send")).toBeDisabled();
  await page.getByTestId("report-text").fill("the table is empty");
  await page.getByTestId("report-picture-switch").click(); // text only: the e2e checks the text path
  await page.getByTestId("report-send").click();
  await expect(page.getByTestId("report-toast")).toHaveAttribute("data-kind", "sent");
  expect(seen).toHaveLength(1);
  expect(seen[0].key).toBe("mock");
  expect(seen[0].body).toContain('"v":1');
  expect(seen[0].body).toContain('"text":"the table is empty"');
  expect(seen[0].body).toMatch(/"app":"(harness|lens|base|draw|monitor|editor)"/);
  expect(seen[0].body).not.toContain("picture.png");
});

test("Ctrl K has the row and it opens the same dialog", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Control+k");
  await page.getByTestId("palette-input").fill("report a problem");
  await page.getByTestId("palette-row").first().click();
  await expect(page.getByTestId("report")).toBeVisible();
});

test("a server that is not reachable keeps the report on this computer", async ({ page }) => {
  await open(page, 500);
  await page.getByTestId("report-flag").click();
  await page.getByTestId("report-text").fill("kept please");
  await page.getByTestId("report-picture-switch").click();
  await page.getByTestId("report-send").click();
  await expect(page.getByTestId("report-toast")).toHaveAttribute("data-kind", "kept");
});
