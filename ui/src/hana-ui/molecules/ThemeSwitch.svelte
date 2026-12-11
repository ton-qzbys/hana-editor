<script lang="ts">
  import { tx } from "../lib/uiText";
  import Segmented from "../atoms/Segmented.svelte";
  import { type IconName } from "../atoms/Icon.svelte";
  import { theme, THEME_CHOICES, type ThemeChoice } from "../lib/theme.svelte";

  const meta: Record<ThemeChoice, { icon: IconName; label: string }> = {
    system: { icon: "monitor", label: tx("ui.theme.system") },
    light: { icon: "sun", label: tx("ui.theme.light") },
    dark: { icon: "moon", label: tx("ui.theme.dark") },
  };
</script>

<Segmented fill label={tx("ui.theme.label")} testid="theme-switch" value={theme.choice} onpick={(id) => theme.set(id as ThemeChoice)} options={THEME_CHOICES.map((c) => ({ id: c, label: meta[c].label, icon: meta[c].icon, testid: `theme-${c}` }))} />
