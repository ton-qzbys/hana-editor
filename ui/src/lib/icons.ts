/** Hana Editor's own 24x24 stroke icons (hana-ui's `registerIcons`). */
export const EDITOR_ICONS: Record<string, string> = {
  // a folder
  folder: "M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z",
  // a branch: two nodes joined to a third
  branch: "M6 4v10M6 18a2 2 0 1 0 0 .01M18 8a2 2 0 1 0 0 .01M18 10c0 4-6 3-12 6M6 4a2 2 0 1 0 0 .01",
  // two panes side by side (split)
  split: "M4 5h16v14H4zM12 5v14",
  // a warning triangle
  alert: "M12 4l9 16H3zM12 10v4M12 17v.01",
  // a four-point spark (AI)
  spark: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM18 16l.8 2.2L21 19l-2.2.8L18 22l-.8-2.2L15 19l2.2-.8z",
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
};
