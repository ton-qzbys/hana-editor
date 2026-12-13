<script lang="ts">
  import Button from "../../hana-ui/atoms/Button.svelte";
  import EmptyState from "../../molecules/EmptyState.svelte";
  import { java as javaState } from "../../lib/java.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
  import type { JavaOverview } from "../../lib/contract";
  /** The Java page is a frame: this lane (L8) shows the empty state when no JDK is found; lane L4 fills in the chip, the list and the outside-terminal check. */
  let java = $state<JavaOverview | null>(null);
  let checked = $state(false);
  async function check() { java = await app.api.javaOverview().catch(() => null); checked = true; }
  $effect(() => { void check(); });
</script>

{#if checked && java && java.jdks.length === 0}
  <EmptyState testid="empty-no-jdk" title={t("empty.noJdk.title")} body={t("empty.noJdk.body")}><Button testid="java-recheck" onclick={check}>{t("empty.recheck")}</Button></EmptyState>
{/if}
<p class="later">{t("settings.java.later")}</p>
<Button testid="java-open-card" onclick={() => (javaState.open = true)}>{t("settings.java.open")}</Button>

<style>.later { margin: var(--space-4) 0 var(--space-3); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
