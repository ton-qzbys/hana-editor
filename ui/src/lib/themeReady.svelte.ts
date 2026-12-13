/** Changes when the theme palettes arrive (lib/editorThemes.ts `loadThemes`), so a view that reads a theme draws again. */
export const themeReady = $state({ n: 0 });
