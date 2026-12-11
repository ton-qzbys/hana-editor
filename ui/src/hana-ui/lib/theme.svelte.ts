/** Theme preference: follow the system, or force light / dark. UI-only, kept in the webview's local storage. */
export type ThemeChoice = "system" | "light" | "dark";
/** localStorage key; an app may set its own with `theme.storageKey = "base.theme"` before `init`. */
export const THEME_KEY = "hana.theme";
export const THEME_CHOICES: ThemeChoice[] = ["system", "light", "dark"];

export function parseChoice(v: unknown): ThemeChoice {
  return v === "light" || v === "dark" || v === "system" ? v : "light";
}

export function resolve(choice: ThemeChoice, systemDark: boolean): "light" | "dark" {
  return choice === "system" ? (systemDark ? "dark" : "light") : choice;
}


class ThemeState {
  storageKey = THEME_KEY;
  /** What a first start (nothing saved) shows. Harness: light; Lens and Base: dark. */
  fallback: ThemeChoice = "light";
  choice = $state<ThemeChoice>("light");
  systemDark = $state(false);
  /** `?theme=dark|light` in the address wins for screenshots and tests, and is never saved. */
  private forced: "light" | "dark" | null = null;
  private mq: MediaQueryList | null = null;

  get resolved(): "light" | "dark" { return this.forced ?? resolve(this.choice, this.systemDark); }

  init(query: URLSearchParams) {
    const q = query.get("theme");
    this.forced = q === "dark" || q === "light" ? q : null;
    let saved: string | null = null;
    try { saved = localStorage.getItem(this.storageKey); } catch { /* private mode */ }
    this.choice = saved === null ? this.fallback : parseChoice(saved);
    this.mq = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;
    this.systemDark = this.mq?.matches ?? false;
    this.mq?.addEventListener("change", (e) => { this.systemDark = e.matches; this.apply(); });
    this.apply();
  }

  set(choice: ThemeChoice) {
    this.choice = choice;
    try { localStorage.setItem(this.storageKey, choice); } catch { /* private mode: keep for this run only */ }
    this.apply();
  }

  private apply() {
    document.documentElement.dataset.theme = this.resolved;
  }
}

export const theme = new ThemeState();
