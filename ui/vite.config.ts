import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { readFileSync } from "node:fs";

// the browser mock says the same version as the app (the real app asks the core)
const version = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")).version as string;

export default defineConfig({
  plugins: [svelte()],
  define: { __EDITOR_VERSION__: JSON.stringify(version) },
  clearScreen: false,
  server: { port: 5185, strictPort: true },
  build: { target: "es2022", sourcemap: false, rollupOptions: { output: { manualChunks: (id) => (id.includes("/src/lib/mock/") ? "mock" : undefined) } } },
  test: { include: ["src/**/*.test.ts"], environment: "node" },
});
