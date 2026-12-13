<script lang="ts">
  import Segmented from "../../hana-ui/atoms/Segmented.svelte";
  import Slider from "../../hana-ui/atoms/Slider.svelte";
  import Switch from "../../hana-ui/atoms/Switch.svelte";
  import Input from "../../hana-ui/atoms/Input.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
  let family = $state(app.settings.font_family);
</script>

<SettingRow title={t("settings.editor.fontSize")} help={t("settings.editor.fontSizeHelp")}>
  <div class="size"><Slider label={t("settings.editor.fontSize")} min={11} max={24} value={app.settings.font_size} onchange={(v) => app.saveSettings({ font_size: v })} /><span data-testid="font-size-value">{app.settings.font_size}</span></div>
</SettingRow>
<SettingRow title={t("settings.editor.organizeOnSave")} help={t("settings.editor.organizeOnSaveHelp")}>
  <Switch label={t("settings.editor.organizeOnSave")} testid="setting-organize-on-save" checked={app.settings.organize_imports_on_save} onchange={(v) => app.saveSettings({ organize_imports_on_save: v })} />
</SettingRow>
<SettingRow title={t("settings.editor.fontFamily")} help={t("settings.editor.fontFamilyHelp")}>
  <Input bind:value={family} mono label={t("settings.editor.fontFamily")} placeholder={t("settings.editor.fontFamilyHint")} testid="setting-font-family" onchange={(v) => app.saveSettings({ font_family: v.trim() })} />
</SettingRow>
<SettingRow title={t("settings.editor.tabSize")} help={t("settings.editor.tabSizeHelp")}>
  <Segmented label={t("settings.editor.tabSize")} testid="setting-tab-size" value={String(app.settings.tab_size)}
    options={[2, 4, 8].map((n) => ({ id: String(n), label: String(n) }))} onpick={(id) => app.saveSettings({ tab_size: Number(id) })} />
</SettingRow>
<SettingRow title={t("settings.editor.formatOnSave")} help={t("settings.editor.formatOnSaveHelp")}>
  <Switch label={t("settings.editor.formatOnSave")} testid="setting-format-on-save" checked={app.settings.format_on_save} onchange={(v) => app.saveSettings({ format_on_save: v })} />
</SettingRow>

<style>
  .size { display: flex; align-items: center; gap: var(--space-3); width: var(--w-key-col); }
  .size span { min-width: var(--space-6); text-align: right; font-size: var(--fs-14); }
</style>
