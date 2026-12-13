import { registerIcons } from "../hana-ui/atoms/Icon.svelte";

/** The icons of Debug, registered when a Debug part loads (not at first paint). */
registerIcons({
  // a bug (Debug)
  bug: "M9 9h6v7a3 3 0 0 1-6 0zM9 9a3 3 0 0 1 6 0M4 12h5M15 12h5M5 6l3 2M19 6l-3 2M5 19l3-2M19 19l-3-2",
  // step over: an arc across a dot
  "step-over": "M4 14a8 8 0 0 1 16 0M17 11l3 3 3-3M12 20a1 1 0 1 0 0 .01",
  // step into: an arrow down to a dot
  "step-into": "M12 3v10M8 9l4 4 4-4M12 20a1 1 0 1 0 0 .01",
  // step out: an arrow up from a dot
  "step-out": "M12 14V4M8 8l4-4 4 4M12 20a1 1 0 1 0 0 .01",
  // pause: two bars
  pause: "M9 5v14M15 5v14",
});
