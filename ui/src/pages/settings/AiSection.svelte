<script lang="ts">
  import Switch from "../../hana-ui/atoms/Switch.svelte";
  import McpCard from "../../organisms/mcp/McpCard.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
</script>

<SettingRow title={t("settings.ai.completion")} help={t("settings.ai.completionHelp")}>
  <Switch label={t("settings.ai.completion")} testid="setting-ai-completion" checked={app.settings.ai_completion} disabled={!app.harnessRunning} disabledReason={t("settings.ai.needsHarness")} onchange={(v) => app.saveSettings({ ai_completion: v })} />
</SettingRow>
<p class="later">{t("settings.ai.later")}</p>
<!-- lane L7; lane L6 adds its own parts above this card -->
<McpCard />

<style>.later { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
