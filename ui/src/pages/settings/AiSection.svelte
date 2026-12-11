<script lang="ts">
  import Switch from "../../hana-ui/atoms/Switch.svelte";
  import McpCard from "../../organisms/mcp/McpCard.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";

  /** Languages AI completion can be switched off for one by one (tech names stay English in Thai text). */
  const LANGS = [["java", "Java"], ["typescript", "TypeScript"], ["javascript", "JavaScript"], ["html", "HTML"], ["css", "CSS"], ["properties", ".properties"], ["env", ".env"]] as const;
  const off = (id: string) => app.settings.ai_completion_off_languages.includes(id);
  const flip = (id: string, on: boolean) => {
    const rest = app.settings.ai_completion_off_languages.filter((x) => x !== id);
    void app.saveSettings({ ai_completion_off_languages: on ? rest : [...rest, id] });
  };
</script>

<SettingRow title={t("settings.ai.completion")} help={t("settings.ai.completionHelp")}>
  <Switch label={t("settings.ai.completion")} testid="setting-ai-completion" checked={app.settings.ai_completion} disabled={!app.harnessRunning} disabledReason={t("settings.ai.needsHarness")} onchange={(v) => app.saveSettings({ ai_completion: v })} />
</SettingRow>
{#if app.settings.ai_completion}
  <SettingRow title={t("settings.ai.langsTitle")} help={t("settings.ai.langsHelp")}>
    <span></span>
  </SettingRow>
  {#each LANGS as [id, name] (id)}
    <SettingRow title={name}>
      <Switch label={t("settings.ai.langSwitch", { name })} testid={`setting-ai-lang-${id}`} checked={!off(id)} disabled={!app.harnessRunning} disabledReason={t("settings.ai.needsHarness")} onchange={(v) => flip(id, v)} />
    </SettingRow>
  {/each}
{/if}
<p class="later">{t("settings.ai.later")}</p>
<!-- lane L7; lane L6 adds its own parts above this card -->
<McpCard />

<style>.later { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
