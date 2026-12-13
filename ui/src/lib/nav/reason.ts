import { app } from "../state.svelte";
import { detailText, hasHelper, helperOf, lsp } from "../lsp.svelte";
import { t } from "../i18n";

/** Why a language question about this file cannot be answered right now, in words, or null when the helper can be asked.
 *  This is what the note at the pointer says instead of nothing. */
export function blockedWords(path: string): string | null {
  if (!hasHelper(path)) return t("nav.why.noHelper");
  const h = helperOf(path);
  if (!h) return null; // a Spring .properties file: answered from the index, no server
  const name = t(`lsp.${h}` as "lsp.java");
  if (h === "java" && app.settings.language_helper_mode === "light") return t("nav.why.light", { name });
  const s = lsp.stateOf(h);
  if (s?.state === "starting") {
    const pct = s.detail?.startsWith("engine.lsp.downloading:") ? s.detail.split(":")[1] : "";
    return pct ? t("nav.why.loadingPct", { name, pct }) : t("nav.why.starting", { name });
  }
  if (s?.state === "failed" || s?.state === "missing") return t("nav.why.failed", { name, why: detailText(s.detail) || t("lsp.state.failed") });
  return null;
}
