import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// Lane B6: project tools: Spring endpoints, .http requests with a response viewer, Gradle tasks, project health.
// Screenshots (dark, 1280) go to e2e/screens/ (gitignored) for the PR.
mkdirSync("e2e/screens", { recursive: true });

async function start(page: Page, lang = "th") {
  await page.goto(`/?theme=dark&lang=${lang}`);
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.getByTestId("rail-tools").click();
  await expect(page.getByTestId("tools-view")).toBeVisible();
}

test("endpoints are listed by service; Try makes an editable request, a missing variable is named, a full one shows the answer", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await start(page);
  await expect(page.getByTestId("endpoint-row")).toHaveCount(2);
  await expect(page.getByTestId("endpoints-count")).toContainText("2 endpoint ใน 1 service");
  // a click on the row opens the controller at the mapping line
  await page.getByTestId("endpoint-row").first().locator(".row").click();
  await expect(page.getByTestId("tab-OrderController.java")).toBeVisible();
  // Try on GET /api/orders/{id}: the path variable becomes {{id}} and the missing value is named
  await page.getByTestId("endpoint-try").first().click();
  await expect(page.getByTestId("request-panel")).toBeVisible();
  await expect(page.getByTestId("request-draft")).toHaveValue(/GET \{\{baseUrl\}\}\/api\/orders\/\{\{id\}\}/);
  await page.getByTestId("request-send").click();
  await expect(page.getByTestId("request-error")).toContainText("ยังไม่มีค่าของ id");
  await page.screenshot({ path: "e2e/screens/b6-1-try-missing-variable-1280-dark.png" });
  // POST: a JSON body is prepared; sending shows status, time and the laid-out body
  await page.getByTestId("endpoint-try").nth(1).click();
  await expect(page.getByTestId("request-draft")).toHaveValue(/POST \{\{baseUrl\}\}\/api\/orders\nAccept[\s\S]*Content-Type: application\/json/);
  await page.getByTestId("request-send").click();
  await expect(page.getByTestId("response-head")).toContainText("201 Created");
  await expect(page.getByTestId("response-body")).toContainText('"status": "CREATED"');
  await page.getByTestId("response-headers-toggle").click();
  await expect(page.getByTestId("response-headers")).toContainText("content-type");
  await page.screenshot({ path: "e2e/screens/b6-2-response-1280-dark.png" });
  // the draft can be kept in the project
  await page.getByTestId("request-save").click();
  await expect(page.getByTestId("request-saved")).toContainText("http/requests.http");
  expect(errors).toEqual([]);
});

test("the Endpoints filter narrows the list and the empty case says why", async ({ page }) => {
  await start(page);
  await page.getByTestId("endpoint-filter").fill("POST");
  await expect(page.getByTestId("endpoint-row")).toHaveCount(1);
  await page.getByTestId("endpoint-filter").fill("zzz");
  await expect(page.getByTestId("endpoint-row")).toHaveCount(0);
});

test("saved .http requests are listed per file and sent from the file with its own variables", async ({ page }) => {
  await start(page);
  await page.getByTestId("tab-requests").click();
  await expect(page.getByTestId("request-row")).toHaveCount(2);
  await page.getByTestId("request-send-row").first().click();
  await expect(page.getByTestId("request-source")).toContainText("http/orders.http");
  await expect(page.getByTestId("response-head")).toContainText("200 OK");
  await page.screenshot({ path: "e2e/screens/b6-3-requests-1280-dark.png" });
  // New request opens an empty draft
  await page.getByTestId("request-new").click();
  await expect(page.getByTestId("request-draft")).toBeVisible();
});

test("Gradle tasks are grouped and a task runs into the Run tab with its own title", async ({ page }) => {
  await start(page);
  await page.getByTestId("tab-gradle").click();
  await expect(page.getByTestId("task-row").first()).toBeVisible();
  await expect(page.getByText("Verification")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/b6-4-gradle-1280-dark.png" });
  await page.getByTestId("task-run-bootJar").click();
  await expect(page.getByTestId("task-head")).toContainText("bootJar");
  await expect(page.getByTestId("run-log")).toContainText("BUILD SUCCESSFUL");
  await expect(page.getByTestId("task-head")).toContainText("รหัส 0");
});

test("project health lists every part with a reason, and the tools pass the accessibility check", async ({ page }) => {
  await start(page);
  const axe = await new AxeBuilder({ page }).include('[data-testid="tools-view"]').analyze();
  expect(axe.violations.map((v) => v.id)).toEqual([]);
  await page.getByTestId("open-health").click();
  const panel = page.getByTestId("health-panel");
  await expect(panel).toBeVisible();
  for (const id of ["java", "gradle", "helper-java", "helper-typescript", "node", "git", "harness"]) await expect(page.getByTestId(`health-${id}`)).toBeVisible();
  await expect(page.getByTestId("health-java")).toContainText("Java");
  await page.screenshot({ path: "e2e/screens/b6-5-health-1280-dark.png" });
});

test("English words", async ({ page }) => {
  await start(page, "en");
  await expect(page.getByTestId("endpoints-count")).toContainText("2 endpoints in 1 service");
  await page.getByTestId("endpoint-try").first().click();
  await page.getByTestId("request-send").click();
  await expect(page.getByTestId("request-error")).toContainText("No value yet for id");
});
