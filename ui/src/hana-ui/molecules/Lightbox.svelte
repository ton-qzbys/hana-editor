<script lang="ts">
  import { dismiss } from "../lib/dismiss";

  /** A picture opened large: no frame and no buttons, the screen behind goes dark. Esc or a click anywhere closes it. */
  interface Props { src: string; alt: string; onclose: () => void }
  let { src, alt, onclose }: Props = $props();
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" data-testid="lightbox" onclick={onclose}>
  <img {src} {alt} use:dismiss={onclose} />
</div>

<style>
  .scrim {
    position: fixed; inset: 0; z-index: var(--z-lightbox); display: grid; place-items: center;
    padding: var(--space-10); background: var(--c-scrim-strong); cursor: zoom-out;
  }
  img { display: block; max-width: 100%; max-height: 100%; object-fit: contain; border-radius: var(--radius-md); filter: brightness(var(--img-dim)); }
</style>
