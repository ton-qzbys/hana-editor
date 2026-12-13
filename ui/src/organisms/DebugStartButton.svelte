<script lang="ts">
  import "../lib/debugIcons";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import type { Service } from "../lib/contract";

  /** The Debug button beside Run for one service (its own file so the Debug words load with the run view, not at first paint). */
  interface Props { service: Service; busy: boolean }
  let { service, busy }: Props = $props();
  void debug.init();
</script>

<Button variant="ghost" size="sm" icon="bug" label={dt("debug.start", { name: service.name })} disabled={debug.active || busy} disabledReason={debug.active ? dt("debug.startBusy") : dt("debug.startRunning", { name: service.name })} onclick={() => debug.start({ kind: "service", service_id: service.id, profiles: service.chosen })} testid="debug-{service.id}" />
