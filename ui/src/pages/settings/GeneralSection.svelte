<script lang="ts">
  import Segmented from "../../hana-ui/atoms/Segmented.svelte";
  import Button from "../../hana-ui/atoms/Button.svelte";
  import TextSizeSwitch from "../../hana-ui/molecules/TextSizeSwitch.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import UpdateCard from "../../organisms/UpdateCard.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
  let dataDir = $state("");
  $effect(() => { void app.api.appInfo().then((i) => (dataDir = i.data_dir)); });
</script>

<SettingRow title={t("settings.language")} help={t("settings.languageHelp")}>
  <Segmented label={t("settings.language")} testid="setting-language" value={app.settings.language}
    options={[{ id: "th", label: t("settings.thai") }, { id: "en", label: t("settings.english") }]} onpick={(id) => app.saveSettings({ language: id })} />
</SettingRow>
<SettingRow title={t("settings.themeLabel")}>
  <Segmented label={t("settings.themeLabel")} testid="setting-theme" value={app.settings.theme}
    options={[{ id: "dark", label: t("settings.themeDark") }, { id: "light", label: t("settings.themeLight") }, { id: "system", label: t("settings.themeSystem") }]} onpick={(id) => app.saveSettings({ theme: id })} />
</SettingRow>
<SettingRow title={t("settings.textSize")}><TextSizeSwitch /></SettingRow>
<SettingRow title={t("settings.firstRun")} help={t("settings.firstRunHelp")}>
  <Button testid="setting-first-run" onclick={() => (app.page = "onboarding")}>{t("settings.firstRunButton")}</Button>
</SettingRow>
<UpdateCard />
<p class="meta" data-testid="settings-version">{t("settings.version", { version: app.version })}</p>
<p class="meta">{t("settings.dataDir")}: <code>{dataDir}</code></p>

<style>
  .meta { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  code { font-family: var(--font-mono); }
</style>
