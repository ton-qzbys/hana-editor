<script lang="ts" module>
  export type BuiltInIcon = "services" | "more" | "send" | "paperclip" | "at" | "stop" | "gear" | "check" | "asterisk" | "circle" | "file" | "plus" | "flower" | "x" | "trash" | "arrow-right" | "play" | "sliders" | "sun" | "moon" | "monitor" | "sidebar" | "chevron-down" | "chevron-up" | "chevron-left" | "chevron-right" | "search" | "chat" | "home" | "shield" | "refresh" | "code" | "expand" | "shrink" | "lock" | "copy" | "info" | "clock" | "link" | "book" | "plug" | "key" | "globe" | "download" | "window" | "undo" | "stack" | "pull-request" | "minus" | "square" | "restore" | "eye" | "eye-off" | "terminal" | "bell" | "star" | "pencil" | "braces" | "panel-right" | "route" | "filter" | "fold" | "wrap" | "follow" | "arrow-up" | "arrow-down" | "pin" | "flag";
  /** A built-in name, or one an app added with `registerIcons`. */
  export type IconName = BuiltInIcon | (string & {});
  // 24x24 stroke icons
  export const ICONS: Record<BuiltInIcon, string> = {
    minus: "M5 12h14",
    // from Hana Lens (docs/differences.md)
    braces: "M8 4H7a2 2 0 0 0-2 2v4a2 2 0 0 1-2 2 2 2 0 0 1 2 2v4a2 2 0 0 0 2 2h1M16 4h1a2 2 0 0 1 2 2v4a2 2 0 0 0 2 2 2 2 0 0 0-2 2v4a2 2 0 0 1-2 2h-1",
    "panel-right": "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM15 5v14",
    route: "M6 21a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 7a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM6 17V11a4 4 0 0 1 4-4h6M18 7v6a4 4 0 0 1-4 4H8",
    filter: "M3 5h18l-7 8v6l-4 2v-8z",
    fold: "M4 6h16M4 12h9M4 18h9M17 11l2 2 2-2",
    wrap: "M4 6h16M4 12h13a3 3 0 0 1 0 6h-4M15 16l-2 2 2 2M4 18h5",
    follow: "M7 5l5 5 5-5M7 12l5 5 5-5M5 20h14",
    "arrow-up": "M12 19V5M6 11l6-6 6 6",
    "arrow-down": "M12 5v14M6 13l6 6 6-6",
    // the system map: three services joined by calls
    services: "M3.5 6a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M15.5 6a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M9.5 18a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M8.5 6h7M7.2 8.2l3.6 7.6M16.8 8.2l-3.6 7.6",
    star: "M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z",
    bell: "M6 16V11a6 6 0 1 1 12 0v5l2 2H4zM10 20a2 2 0 0 0 4 0",
    terminal: "M3 5h18v14H3zM7 10l3 2-3 2M12 15h5",
    eye: "M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
    "eye-off": "M3 3l18 18M10.6 5.1A9.7 9.7 0 0 1 12 5c6.4 0 10 7 10 7a17 17 0 0 1-3 3.8M6.6 6.7A16.8 16.8 0 0 0 2 12s3.6 7 10 7a9.6 9.6 0 0 0 4.2-1M9.9 9.9a3 3 0 0 0 4.2 4.2",
    square: "M6 6h12v12H6z",
    restore: "M9 9h9v9H9zM6 15V6h9",
    stack: "M12 3l9 5-9 5-9-5zM3 12.5l9 5 9-5M3 16.5l9 5 9-5",
    "pull-request": "M6 3a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM6 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM18 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM6 9v6M18 15V9a3 3 0 0 0-3-3h-4M13 4l-2 2 2 2",
    more: "M4.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0M10.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0M16.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0",
    send: "M12 19V5M5 12l7-7 7 7",
    paperclip: "M21 11l-8.6 8.6a5 5 0 0 1-7.1-7.1L14 3.8a3.3 3.3 0 0 1 4.7 4.7l-8.6 8.6a1.7 1.7 0 0 1-2.4-2.4L15 6.8",
    at: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0zm0 0v1.5a2.5 2.5 0 0 0 5 0V12a9 9 0 1 0-3.5 7.1",
    stop: "M7 7h10v10H7z",
    gear: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
    check: "M5 12.5l4.5 4.5L19 7.5",
    asterisk: "M12 4v16M5.1 8l13.8 8M5.1 16l13.8-8",
    circle: "M12 20a8 8 0 1 0 0-16 8 8 0 0 0 0 16z",
    file: "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M9 13h6M9 17h6",
    plus: "M12 5v14M5 12h14",
    flower: "M12 3.5c1.6 0 2.6 1.4 2.3 3 1.5-.6 3.1.1 3.6 1.6.5 1.5-.5 2.9-2 3.4 1.2 1.1 1.3 2.8.1 3.9-1.2 1.1-2.8.9-3.9-.2-.3 1.6-1.6 2.6-3.1 2.2-1.5-.4-2.2-1.9-1.7-3.4-1.6.1-2.9-1-2.9-2.6 0-1.6 1.3-2.5 2.9-2.4-.9-1.2-.7-2.9.7-3.8 1.4-.9 3-.4 3.8.9.2-1.5 1.1-2.5 2.2-2.5z",
    x: "M6 6l12 12M18 6L6 18",
    pencil: "M4 20h4L19 9l-4-4L4 16v4M13 7l4 4",
    // a pinned item (Harness's drawing; Lens pins log lines with it)
    flag: "M5 21V4M5 4h11l-2 4 2 4H5",
    pin: "M9 3h6l-1 6 3 3v2H7v-2l3-3zM12 14v7",
    trash: "M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3",
    "arrow-right": "M5 12h14M13 6l6 6-6 6",
    play: "M8 5l11 7-11 7z",
    sun: "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
    moon: "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z",
    monitor: "M4 4h16a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM8 21h8M12 17v4",
    sidebar: "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM9 5v14",
    "chevron-down": "M6 9l6 6 6-6",
    "chevron-up": "m18 15-6-6-6 6",
    "chevron-left": "M15 6l-6 6 6 6",
    "chevron-right": "M9 6l6 6-6 6",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5",
    shield: "M12 3l8 3v6c0 4.5-3.2 8.3-8 9-4.8-.7-8-4.5-8-9V6zM9 12l2 2 4-4",
    home: "M4 11l8-7 8 7M6 10v9a1 1 0 0 0 1 1h3v-6h4v6h3a1 1 0 0 0 1-1v-9",
    chat: "M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z",
    refresh: "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
    code: "M9 8l-4 4 4 4M15 8l4 4-4 4",
    download: "M12 4v11M7 10l5 5 5-5M5 20h14",
    window: "M3 5h18v14H3zM3 9h18M10 13l-2 2 2 2M14 13l2 2-2 2",
    undo: "M9 14l-5-5 5-5M4 9h10a6 6 0 0 1 0 12h-3",
    expand: "M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7",
    shrink: "M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7",
    copy: "M9 9h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1zM16 9V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3",
    info: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 7.5v.5",
    clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2",
    link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
    lock: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3",
    book: "M4 5a2 2 0 0 1 2-2h5v16H6a2 2 0 0 0-2 2zM20 5a2 2 0 0 0-2-2h-5v16h5a2 2 0 0 1 2 2zM4 5v16M20 5v16",
    plug: "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4",
    key: "M8 21a5 5 0 1 0 0-10 5 5 0 0 0 0 10zM11.5 12.5L20 4M17 7l2.5 2.5M14.5 9.5L17 12",
    globe: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9M12 3c-2.5 2.5-3.5 5.5-3.5 9s1 6.5 3.5 9",
    sliders: "M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4",
  };
  const extra: Record<string, string> = {};
  /** An app adds its own 24x24 stroke paths (a database cylinder, a key …) once at start, before mounting. Built-in names win. */
  export function registerIcons(paths: Record<string, string>) { for (const [k, v] of Object.entries(paths)) if (!(k in ICONS)) extra[k] = v; }
  export const iconPath = (name: string): string => (ICONS as Record<string, string>)[name] ?? extra[name] ?? "";
</script>

<script lang="ts">
  interface Props { name: IconName; size?: "sm" | "md" | "lg"; label?: string }
  let { name, size = "md", label }: Props = $props();
</script>

<svg class="icon {size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : "true"}>
  <path d={iconPath(name)} />
</svg>

<style>
  .icon { flex: none; display: inline-block; vertical-align: middle; }
  .sm { width: var(--space-3); height: var(--space-3); }
  .md { width: var(--space-4); height: var(--space-4); }
  .lg { width: var(--space-6); height: var(--space-6); }
</style>
