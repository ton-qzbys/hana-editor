<script lang="ts">
  /** A settings page whose part has not landed: one line that says what will be here. */
  let { words }: { words: string } = $props();
</script>

<p class="later" data-testid="settings-later">{words}</p>

<style>.later { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
