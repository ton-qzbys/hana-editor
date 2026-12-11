import { app } from "./state.svelte";
import type { OpenLink } from "./contract";
import { words } from "./words";
import { t } from "./i18n";
import { ops } from "./fileOps.svelte";

/** `hanaeditor://open?...` links (from Harness or another Hana app): the core sends each as a `link_open` event; the ones that arrived before
 *  the window listened are taken once at start. A link opens the file at its line; a bad one says why. */
async function handle(l: OpenLink) {
  if (l.error) { ops.say({ text: t("link.failed", { why: words(l.error, "error.harness") }) }); return; }
  if (l.path) await app.openAt(l.path, l.line ?? 1, l.col ?? 1).catch(() => ops.say({ text: t("link.failed", { why: words("engine.linkUnknownFolder", "error.harness") }) }));
}

export function openLinks(): () => void {
  let off: (() => void) | undefined;
  let gone = false;
  void app.api.onLinkOpen((l) => void handle(l)).then(async (o) => {
    if (gone) { o(); return; }
    off = o;
    for (const l of await app.api.takeOpenLinks().catch(() => [])) await handle(l);
  });
  return () => { gone = true; off?.(); };
}
