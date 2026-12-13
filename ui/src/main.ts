import "./hana-ui/base.css";
import "./app-tokens.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { app } from "./lib/state.svelte";
import { createTauriApi, inTauri } from "./lib/api";
import { registerIcons } from "./hana-ui/atoms/Icon.svelte";
import { EDITOR_ICONS } from "./lib/icons";
import { textSize } from "./hana-ui/lib/textSize.svelte";
import { pageZoom } from "./hana-ui/lib/pageZoom.svelte";
import { theme } from "./hana-ui/lib/theme.svelte";
import "./lib/i18n";

async function boot() {
  registerIcons(EDITOR_ICONS);
  // dark is the default theme (taste), the other Hana apps' rule
  theme.storageKey = "editor.theme";
  theme.fallback = "dark";
  theme.init(new URLSearchParams(location.search));
  // text size and page zoom before anything is measured: both change what fits (hana-ui)
  textSize.storageKey = "editor.textSize";
  textSize.init(new URLSearchParams(location.search));
  await pageZoom.initApp("editor.zoom");
  if (new URLSearchParams(location.search).has("review1")) {
    // review-1 mock scenes (never shipped): static screens for ต้นอ่อน's picks
    const { default: Review1 } = await import("./mock-review1/Review1.svelte");
    mount(Review1, { target: document.getElementById("app")! });
    return;
  }
  const real = inTauri();
  // the mock is its own chunk: the real app never loads it
  try {
    await app.init(real ? await createTauriApi() : (await import("./lib/mock")).createMockApi(), !real);
  } catch (e) {
    // the window always draws: a start step that failed leaves the app on its empty state instead of a black window
    console.error("start", e);
  }
  mount(App, { target: document.getElementById("app")! });
}
void boot();
