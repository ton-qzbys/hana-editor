<script lang="ts">
  import { tx } from "../lib/uiText";
  import Segmented from "../atoms/Segmented.svelte";
  import { textSize, TEXT_SIZES, TEXT_SCALE, type TextSize } from "../lib/textSize.svelte";
  /** The Settings row for the text size: 90 / 100 / 115 / 130 %, in words (the same four steps as Harness). */
  let { describedby }: { describedby?: string } = $props();
</script>

<Segmented fill label={tx("ui.textSize.label")} {describedby} testid="text-size" value={textSize.choice} onpick={(id) => textSize.set(id as TextSize)} options={TEXT_SIZES.map((c) => ({ id: c, label: `${Math.round(TEXT_SCALE[c] * 100)}%`, testid: `text-size-${c}` }))} />
