/** i18n core shared by every Hana app. The app keeps its own catalogs (th + en side by side) and builds its `t` with `createT`;
 *  hana-ui's own words live in `../i18n/{th,en}.ts` (keys start with `ui.`). The language is read once at start and a change
 *  reloads the window, so texts held in constants follow it too. Plain TypeScript, no runes, so Node tests can load it. */
export type Locale = "th" | "en";
export type LocaleChoice = Locale | "system";
export const LOCALE_CHOICES: LocaleChoice[] = ["th", "en", "system"];

export function parseLocaleChoice(v: unknown, fallback: LocaleChoice = "system"): LocaleChoice {
  return v === "th" || v === "en" || v === "system" ? v : fallback;
}

/** "system" follows the device language: Thai for Thai devices, English for the rest. */
export function resolveLocale(choice: LocaleChoice, deviceLang: string): Locale {
  if (choice !== "system") return choice;
  return /^th\b/i.test(deviceLang) ? "th" : "en";
}

/** English person forms: `{user?you are|{user} is}` is the first words while the user has no name (`{user}` is "you") and the
 *  second once they do. Thai never uses it. Same cases as Harness's `lang.rs` `person`. */
export function person(text: string, named: boolean): string {
  return text.includes("{user?") ? text.replace(/\{user\?((?:[^{}|]|\{user\})*)\|((?:[^{}|]|\{user\})*)\}/g, (_m, one: string, other: string) => (named ? other : one)) : text;
}

/** English plural forms: `{n#file|files}` is the first words when `n` is exactly 1 and the second otherwise (also when `n` has
 *  no value, so a missing count shows the plural). Thai needs none. */
export function plural(text: string, value: (name: string) => unknown): string {
  return text.includes("#") ? text.replace(/\{(\w+)#([^|{}]*)\|([^|{}]*)\}/g, (_m, k: string, one: string, other: string) => (Number(value(k)) === 1 ? one : other)) : text;
}

/** Fills `{name}` (plural and person forms first). A name with no value stays as written, so a missing value is easy to see.
 *  `named`: whether `{user}` is a real name (person forms); defaults to false. */
export function format(text: string, params?: Record<string, unknown>, named = false): string {
  if (!params) return text;
  if ("user" in params) text = person(text, named);
  return plural(text, (k) => (k in params ? params[k] : undefined)).replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m));
}

export interface I18nOptions {
  /** localStorage key of the person's choice, e.g. "base.locale". */
  storageKey?: string;
  /** What a first start uses. */
  fallback?: LocaleChoice;
  /** For an app that switches language live (no reload, Hana Lens): a function that reads the app's own reactive language
   *  (a Svelte `$state`). Every `t` calls it first, so a screen showing hana-ui words redraws when the language changes. */
  track?: () => unknown;
}

class I18nState {
  choice: LocaleChoice = "system";
  storageKey = "hana.locale";
  fallback: LocaleChoice = "system";
  private deviceLang = "th";
  /** `?lang=en|th` in the address wins for screenshots and tests, and is never saved. */
  private forced: Locale | null = null;
  /** See `I18nOptions.track`. */
  track: (() => unknown) | null = null;

  constructor() { this.init(); }

  get resolved(): Locale { return this.forced ?? resolveLocale(this.choice, this.deviceLang); }

  /** Apps call it once at start with their own storage key. */
  configure(opts: I18nOptions) {
    if (opts.storageKey) this.storageKey = opts.storageKey;
    if (opts.fallback) this.fallback = opts.fallback;
    if (opts.track) this.track = opts.track;
    this.init();
  }

  init(query = new URLSearchParams(typeof location === "object" ? location.search : "")) {
    const q = query.get("lang");
    this.forced = q === "en" || q === "th" ? q : null;
    let saved: unknown = null;
    try { saved = localStorage.getItem(this.storageKey); } catch { /* private mode or Node */ }
    this.choice = parseLocaleChoice(saved, this.fallback);
    this.deviceLang = typeof navigator === "object" && navigator.language ? navigator.language : "th";
    if (typeof document === "object") document.documentElement.lang = this.resolved;
  }

  /** Saves the choice and reloads the window so every screen starts again in that language. */
  set(choice: LocaleChoice, reload = true) {
    this.choice = choice;
    try { localStorage.setItem(this.storageKey, choice); } catch { /* private mode: keep for this run only */ }
    if (typeof document === "object") document.documentElement.lang = this.resolved;
    if (reload && typeof location === "object" && typeof location.reload === "function") location.reload();
  }

  /** For tests: force a language without the address bar. */
  force(l: Locale | null) { this.forced = l; }
}

export const i18n = new I18nState();

/** Locale tag for Intl: dates, times and numbers follow the app language. */
export const intlTag = (): string => (i18n.resolved === "en" ? "en-GB" : "th-TH");

export type Catalog = Record<string, string>;
/** The `t` of one pair of catalogs: the English text when English is in use, else the Thai one; a missing English text falls
 *  back to the Thai one, a missing key shows the key. `named` (optional) says whether `{user}` is a real name. */
export function createT<K extends string>(th: Record<K, string>, en: Partial<Record<K, string>>, named?: () => boolean) {
  return (key: K, params?: Record<string, unknown>): string =>
    (i18n.track?.(), format((i18n.resolved === "en" ? en[key] : th[key]) ?? th[key] ?? key, params, named?.() ?? false));
}

/** Numbers in the app language (tabular digits are a CSS matter). */
export function formatNumber(n: number, decimals?: number | null): string {
  return new Intl.NumberFormat(intlTag(), decimals == null ? {} : { minimumFractionDigits: decimals, maximumFractionDigits: decimals }).format(n);
}
