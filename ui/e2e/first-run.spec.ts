import { expect, test, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync } from "node:fs";

// L8: the first run (onboarding), the Settings pages, the keymap, and the empty states (no folder, no JDK, Harness not running).
// Screenshots (dark, 1280) go to e2e/screens/ (gitignored) for the PR.
mkdirSync("e2e/screens", { recursive: true });

const settingsOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem("editor.mock.settings") ?? "{}"));
const openKeys = async (page: Page) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-keys"]');
  await expect(page.getByTestId("keymap")).toBeVisible();
};

test("first run: from VS Code with a theme, then everything is saved", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/?theme=dark&lang=th&scene=first-run");
  await expect(page.getByTestId("onboarding")).toBeVisible();
  await expect(page.getByTestId("from-vscode")).toHaveAttribute("aria-checked", "true");
  await expect(page.getByTestId("import-list")).toContainText("2");
  await expect(page.getByTestId("import-list")).toContainText("One Dark Pro");
  await expect(page.getByTestId("tick-extensions")).toBeDisabled();
  await page.screenshot({ path: "e2e/screens/8-first-run-1280-dark.png" });
  expect((await new AxeBuilder({ page }).disableRules(["color-contrast"]).analyze()).violations).toEqual([]);

  await page.click('[data-testid="onboard-next"]');
  await expect(page.getByTestId("theme-grid")).toBeVisible();
  await expect(page.getByTestId("theme-one-dark")).toHaveAttribute("aria-checked", "true"); // the VS Code theme is picked for us
  await page.click('[data-testid="theme-dracula"]');
  await expect(page.getByTestId("theme-dracula")).toHaveAttribute("aria-checked", "true");
  await page.screenshot({ path: "e2e/screens/8b-first-run-themes-1280-dark.png" });
  await page.click('[data-testid="onboard-next"]');
  await expect(page.getByTestId("onboard-language")).toBeVisible();
  await page.click('[data-testid="onboard-next"]');
  await expect(page.getByTestId("onboard-harness")).toContainText("Hana Harness");
  await page.click('[data-testid="onboard-next"]');
  await expect(page.getByTestId("file-tree")).toBeVisible();
  const s = await settingsOf(page);
  expect(s).toMatchObject({ onboarded: true, keymap: "vscode", editor_theme: "dracula", tab_size: 4, font_size: 14, font_family: "JetBrains Mono" });
  expect(s.keys).toEqual({ "file.quickOpen": "Mod+Alt+P", "editor.duplicateLine": "Mod+Shift+D" });
  expect(s.imported_recent).toHaveLength(6);
  expect(errors).toEqual([]);
});

test("first run: IntelliJ picks that shortcut set and skip keeps the defaults", async ({ page, browser }) => {
  await page.goto("/?theme=dark&lang=en&scene=first-run");
  await page.click('[data-testid="from-intellij"]');
  await expect(page.getByTestId("import-list")).toHaveCount(0);
  await page.click('[data-testid="onboard-next"]');
  await page.click('[data-testid="onboard-next"]');
  await page.click('[data-testid="onboard-next"]');
  await page.click('[data-testid="onboard-next"]');
  expect(await settingsOf(page)).toMatchObject({ onboarded: true, keymap: "intellij", keys: {} });

  const second = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  await second.goto("/?theme=dark&lang=en&scene=first-run");
  await second.click('[data-testid="onboard-skip"]');
  await expect(second.getByTestId("file-tree")).toBeVisible();
  expect(await settingsOf(second)).toMatchObject({ onboarded: true, keymap: "vscode", editor_theme: "hana-dark" });
});

test("settings can open the first run again", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="setting-first-run"]');
  await expect(page.getByTestId("onboarding")).toBeVisible();
});

test("keymap: search by words and by key, presets, change, conflict, reset", async ({ page }) => {
  await openKeys(page);
  await expect(page.getByTestId("key-file.quickOpen")).toContainText("Ctrl P");
  await page.screenshot({ path: "e2e/screens/11-keymap-1280-dark.png" });
  expect((await new AxeBuilder({ page }).disableRules(["color-contrast"]).analyze()).violations).toEqual([]);

  await page.fill('[data-testid="keymap-search"]', "ctrl shift p");
  await expect(page.getByTestId("key-palette.commands")).toBeVisible();
  await expect(page.getByTestId("key-file.save")).toHaveCount(0);
  await page.fill('[data-testid="keymap-search"]', "บันทึก");
  await expect(page.getByTestId("key-file.save")).toBeVisible();
  await page.fill('[data-testid="keymap-search"]', "zzzz");
  await expect(page.getByTestId("keymap-empty")).toBeVisible();
  await page.fill('[data-testid="keymap-search"]', "");

  await page.click('[data-testid="keymap-preset"] >> text=IntelliJ IDEA');
  await expect(page.getByTestId("key-file.quickOpen")).toContainText("Ctrl Shift N");
  await expect(page.getByTestId("key-search.everywhere")).toContainText("Shift Shift");
  await page.click('[data-testid="keymap-preset"] >> text=VS Code');

  // change a key: the next press is the new key (Esc cancels)
  await page.click('[data-testid="key-edit-view.sidebar"]');
  await expect(page.getByTestId("keymap-press")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("keymap-press")).toHaveCount(0);
  await page.click('[data-testid="key-edit-view.sidebar"]');
  await page.keyboard.press("Control+Alt+9");
  await expect(page.getByTestId("key-view.sidebar")).toContainText("Ctrl Alt 9");
  await expect(page.getByTestId("keymap-own-count")).toContainText("1");
  await page.keyboard.press("Control+b"); // the old key does nothing now
  expect((await settingsOf(page)).keys).toEqual({ "view.sidebar": "Mod+Alt+9" });

  // a key another command has asks first, and "use anyway" shows the conflict
  await page.click('[data-testid="key-edit-view.bottomPanel"]');
  await page.keyboard.press("Control+Alt+9");
  await expect(page.getByTestId("keymap-ask")).toContainText("Ctrl Alt 9");
  await page.click('[data-testid="keymap-use-anyway"]');
  await expect(page.getByTestId("keymap-conflicts")).toBeVisible();
  await expect(page.getByTestId("key-conflict-view.sidebar")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/11b-keymap-conflict-1280-dark.png" });

  await page.click('[data-testid="key-reset-view.bottomPanel"]');
  await expect(page.getByTestId("keymap-conflicts")).toHaveCount(0);
  await page.click('[data-testid="key-remove-view.sidebar"]');
  await expect(page.getByTestId("key-view.sidebar")).toContainText("ไม่มีปุ่ม");
  await page.click('[data-testid="keymap-reset-all"]');
  expect((await settingsOf(page)).keys).toEqual({});
  await expect(page.getByTestId("key-view.sidebar")).toContainText("Ctrl B");
});

test("keys run the commands: Ctrl B folds the sidebar, Ctrl J the bottom panel, an own key works, IntelliJ's Alt 1 too", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.keyboard.press("Control+b");
  await expect(page.getByTestId("file-tree")).toBeHidden();
  await page.keyboard.press("Control+b");
  await expect(page.getByTestId("file-tree")).toBeVisible();
  await page.keyboard.press("Control+j");
  await expect(page.getByTestId("bottom-panel")).toBeVisible();
  await page.keyboard.press("Control+,");
  await expect(page.getByTestId("settings-page")).toBeVisible();

  await page.click('[data-testid="settings-keys"]');
  await page.click('[data-testid="keymap-preset"] >> text=IntelliJ IDEA');
  await page.click('[data-testid="rail-explorer"]');
  await page.keyboard.press("Alt+1");
  await expect(page.getByTestId("file-tree")).toBeHidden();
});

test("settings pages: editor, themes, helpers, AI, Harness, frames", async ({ page }) => {
  await page.goto("/?theme=dark&lang=en");
  await page.waitForSelector('[data-testid="file-tree"]');
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-editor"]');
  await page.click('[data-testid="setting-tab-size"] >> text=2');
  await page.fill('[data-testid="setting-font-family"]', "Fira Code");
  await page.keyboard.press("Tab");
  await page.click('[data-testid="setting-format-on-save"]');
  expect(await settingsOf(page)).toMatchObject({ tab_size: 2, font_family: "Fira Code", format_on_save: true });
  await page.screenshot({ path: "e2e/screens/12-settings-editor-1280-dark.png" });

  await page.click('[data-testid="settings-theme"]');
  await page.click('[data-testid="theme-github-light"]');
  await page.hover('[data-testid="theme-nord"]');
  await expect(page.getByTestId("theme-sample")).toBeVisible();
  expect((await settingsOf(page)).editor_theme).toBe("github-light");
  await page.screenshot({ path: "e2e/screens/13-settings-themes-1280-dark.png" });

  await page.click('[data-testid="settings-helpers"]');
  await page.click('[data-testid="setting-helper-mode"] >> text=Light mode');
  expect((await settingsOf(page)).language_helper_mode).toBe("light");
  await page.click('[data-testid="settings-ai"]');
  await page.click('[data-testid="setting-ai-completion"]');
  expect((await settingsOf(page)).ai_completion).toBe(false);
  await page.click('[data-testid="settings-harness"]');
  await expect(page.getByTestId("harness-running")).toContainText("Claude Haiku");
  for (const s of ["java", "git", "terminal"]) { await page.click(`[data-testid="settings-${s}"]`); await expect(page.getByTestId("settings-page")).toBeVisible(); }
});

test("empty states: no folder open, no JDK, Hana Harness not running", async ({ page }) => {
  await page.goto("/?theme=dark&lang=th&scene=no-project");
  await expect(page.getByTestId("no-project")).toBeVisible();
  await expect(page.getByTestId("open-folder")).toBeEnabled();
  await page.screenshot({ path: "e2e/screens/14-no-project-1280-dark.png" });
  await page.click('[data-testid="recent-/demo/order-service"]');
  await expect(page.getByTestId("file-tree")).toBeVisible();

  await page.goto("/?theme=dark&lang=th&scene=no-jdk");
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-java"]');
  await expect(page.getByTestId("empty-no-jdk")).toBeVisible();
  await page.screenshot({ path: "e2e/screens/15-no-jdk-1280-dark.png" });

  await page.goto("/?theme=dark&lang=th&scene=no-harness");
  await page.click('[data-testid="rail-settings"]');
  await page.click('[data-testid="settings-harness"]');
  await expect(page.getByTestId("empty-no-harness")).toBeVisible();
  await page.click('[data-testid="settings-ai"]');
  await expect(page.getByTestId("setting-ai-completion")).toBeDisabled();
  await page.screenshot({ path: "e2e/screens/16-no-harness-1280-dark.png" });
});

test("first run: changing the language keeps the step and the choices made so far (en -> th -> en)", async ({ page }) => {
  await page.goto("/?theme=dark&scene=first-run");
  await page.click('[data-testid="from-intellij"]');
  await page.click('[data-testid="onboard-next"]');
  await page.click('[data-testid="theme-dracula"]');
  await page.click('[data-testid="onboard-next"]');
  const lang = page.getByTestId("onboard-language");
  for (const label of ["English", "ไทย", "English"]) {
    await Promise.all([page.waitForEvent("load"), lang.getByRole("radio", { name: label }).click()]);
    await expect(page.getByTestId("onboard-language")).toBeVisible(); // still step 3, not back to "where you come from"
    await expect(page.getByTestId("onboard-step-3")).toHaveAttribute("aria-current", "step");
  }
  await page.click('[data-testid="onboard-back"]');
  await expect(page.getByTestId("theme-dracula")).toHaveAttribute("aria-checked", "true");
  await page.click('[data-testid="onboard-back"]');
  await expect(page.getByTestId("from-intellij")).toHaveAttribute("aria-checked", "true");
});
