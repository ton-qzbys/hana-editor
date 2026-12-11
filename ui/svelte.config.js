import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
export default {
  preprocess: vitePreprocess(),
  // Scoped class names carry the component name (`s-Composer-1a2b3c`) so the design audit (e2e/design-audit.spec.ts) can say which component an element belongs to.
  compilerOptions: { cssHash: ({ hash, css, name }) => `s-${name}-${hash(css)}` },
};
