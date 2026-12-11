<script lang="ts">
  import { tip } from "../lib/tooltip";
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import { ariaCombo, withCombo } from "../lib/keys";
  import { tx } from "../lib/uiText";
  interface Props {
    variant?: "primary" | "secondary" | "ghost";
    size?: "sm" | "md";
    icon?: IconName;
    /** Required for icon-only buttons (accessible name + tooltip). With visible words it is only the tooltip:
     *  the words stay the name, so voice control can say what it sees (axe label-content-name-mismatch). */
    label?: string;
    disabled?: boolean;
    /** A greyed-out button always says why (taste 13). A button with words shows it as small text right after itself
     *  (a tooltip alone never reaches keyboard or touch users); an icon-only button keeps it as tooltip + description. */
    disabledReason?: string;
    /** The screen already shows this reason in its own line next to the button: do not repeat it. */
    quietReason?: boolean;
    type?: "button" | "submit";
    onclick?: (e: MouseEvent) => void;
    testid?: string;
    /** For a button that shows or hides something (aria-expanded / aria-controls). */
    expanded?: boolean;
    /** For a button that switches something on and off (aria-pressed). */
    pressed?: boolean;
    controls?: string;
    /** `data-guide` anchor of the app map (lib/appMap.ts). */
    guide?: string;
    /** The shortcut that does the same, as combos ("Mod+B", lib/keys.ts): named in the tooltip, "ซ่อนแถบด้านข้าง (Ctrl B)", and in aria-keyshortcuts. */
    keys?: string | string[];
    children?: Snippet;
  }
  let { variant = "secondary", size = "md", icon, label, disabled = false, disabledReason, quietReason = false, type = "button", onclick, testid, expanded, pressed, controls, guide, keys, children }: Props = $props();
  const uid = $props.id();
  const hint = $derived(label && keys ? withCombo(label, keys, tx("ui.keys.or")) : label);
  const showWhy = $derived(disabled && !!disabledReason && !!children && !quietReason);
</script>

<button class="btn {variant} {size}" class:icon-only={!children} {type} {disabled} {onclick} data-testid={testid} data-guide={guide} aria-label={children ? undefined : label} aria-expanded={expanded} aria-pressed={pressed} aria-controls={expanded ? controls : undefined} use:tip={disabled && disabledReason ? disabledReason : hint} aria-keyshortcuts={keys && !disabled ? ariaCombo(keys) : undefined} aria-describedby={showWhy ? `${uid}-why` : undefined}>
  {#if icon}<Icon name={icon} size={size === "sm" ? "sm" : "md"} />{/if}
  {#if children}<span>{@render children()}</span>{/if}
</button>
{#if showWhy}<span class="why" id="{uid}-why" data-testid="disabled-reason">{disabledReason}</span>{/if}

<style>
  .btn {
    display: inline-flex; align-items: center; justify-content: center; gap: var(--space-2);
    /* a button never gives up width to its neighbours: in a tight row (1024 wide at 130% text) the words would break onto two lines and an icon button would drop under 28 px */
    flex-shrink: 0;
    border: var(--border-w) solid transparent; border-radius: var(--radius-md);
    font-weight: var(--fw-medium); line-height: var(--lh-ui);
    transition: background var(--dur-fast) var(--ease), border-color var(--dur-fast) var(--ease), transform var(--dur-fast) var(--ease);
  }
  /* sizes of the new look: 32 px and 28 px high (28 is the smallest target the design audit accepts) */
  .md { font-size: var(--fs-14); padding: var(--space-1) var(--space-3); min-height: var(--h-control); }
  .sm { font-size: var(--fs-13); padding: var(--space-1) var(--space-3); min-height: var(--h-control-sm); }
  .icon-only.md { padding: var(--space-1); width: var(--space-8); }
  .icon-only.sm { padding: var(--space-1); width: var(--space-7); }
  /* one primary for every button: the deeper accent keeps words on it at 4.5:1 in light and dark (#143) */
  .primary { background: var(--c-accent-strong); color: var(--c-on-accent-strong); }
  .primary:hover:not(:disabled) { background: var(--c-accent-strong-hover); }
  .secondary { background: var(--c-surface); border-color: var(--c-border); color: var(--c-text); }
  .secondary:hover:not(:disabled) { background: var(--c-surface-sunken); }
  .ghost { background: transparent; color: var(--c-text-muted); }
  .ghost:hover:not(:disabled) { background: var(--c-surface-sunken); color: var(--c-text); }
  .btn:active:not(:disabled) { transform: scale(0.97); }
  .btn:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .btn:disabled { opacity: 0.5; cursor: not-allowed; }
  .why { align-self: center; margin-inline-start: var(--space-2); font-size: var(--fs-12); line-height: var(--lh-ui); color: var(--c-text-muted); }
</style>
