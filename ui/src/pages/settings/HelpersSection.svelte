<script lang="ts">
  import Segmented from "../../hana-ui/atoms/Segmented.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
</script>

<SettingRow title={t("settings.helpers.mode")} help={t("settings.helpers.modeHelp")}>
  <Segmented label={t("settings.helpers.mode")} testid="setting-helper-mode" value={app.settings.language_helper_mode}
    options={[{ id: "on_open", label: t("settings.helpers.onOpen") }, { id: "always", label: t("settings.helpers.always") }, { id: "light", label: t("settings.helpers.light"), about: t("settings.helpers.lightAbout") }]}
    onpick={(id) => app.saveSettings({ language_helper_mode: id })} />
</SettingRow>
<p class="later">{t("settings.helpers.later")}</p>
<p class="later" data-testid="java-helper-version">{t("settings.helpers.javaVersion")}</p>

<style>.later { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
