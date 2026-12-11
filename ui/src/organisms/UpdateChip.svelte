<script lang="ts">
  import { tick } from "svelte";
  import StatusItem from "../hana-ui/molecules/StatusItem.svelte";
  import { updates, chipShown } from "../lib/update.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";
  /** The status bar chip of the in-app update: only an offer, an install running or a failed install. Loaded a few seconds after start
   *  (App.svelte), which also makes the one quiet check of the download site. */
  $effect(() => { void updates.start(app.api); });
  const up = $derived(updates.state);
  const words = $derived(up.kind === "offer" ? t("update.chipOffer", { version: up.version }) : up.kind === "installing" ? t("update.chipInstalling") : t("update.chipFailed"));
  async function open() { app.settingsSection = "general"; app.page = "settings"; await tick(); document.getElementById("update")?.scrollIntoView({ block: "nearest" }); }
</script>

{#if chipShown(up)}<StatusItem dot={up.kind === "failed" ? "danger" : "ask"} {words} tipText={t("update.chipTip")} testid="status-update" onclick={open} />{/if}
