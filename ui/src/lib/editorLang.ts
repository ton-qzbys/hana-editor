import type { Extension } from "@codemirror/state";
import type { Lang } from "./files";

/** The CodeMirror language of a file kind, loaded the first time a file of that kind opens (each language is its own chunk, so the
 *  first paint carries none of them: bundle budget < 400 kB). `.env` and Spring `.properties` share the properties mode; Gradle is
 *  Groovy. An unknown kind answers no extension. */
const LOADERS: Partial<Record<Lang, () => Promise<Extension>>> = {
  java: async () => (await import("@codemirror/lang-java")).java(),
  typescript: async () => (await import("@codemirror/lang-javascript")).javascript({ typescript: true, jsx: true }),
  javascript: async () => (await import("@codemirror/lang-javascript")).javascript({ jsx: true }),
  html: async () => (await import("@codemirror/lang-html")).html(),
  css: async () => (await import("@codemirror/lang-css")).css(),
  json: async () => (await import("@codemirror/lang-json")).json(),
  yaml: async () => (await import("@codemirror/lang-yaml")).yaml(),
  markdown: async () => (await import("@codemirror/lang-markdown")).markdown(),
  properties: () => legacy("properties"),
  env: () => legacy("properties"),
  gradle: () => legacy("groovy"),
};

async function legacy(mode: "properties" | "groovy"): Promise<Extension> {
  const { StreamLanguage } = await import("@codemirror/language");
  if (mode === "properties") return StreamLanguage.define((await import("@codemirror/legacy-modes/mode/properties")).properties);
  return StreamLanguage.define((await import("@codemirror/legacy-modes/mode/groovy")).groovy);
}

const cache = new Map<Lang, Promise<Extension>>();

/** The language extension for a file kind (cached: the second Java file loads nothing). */
export function loadLanguage(lang: Lang): Promise<Extension> {
  const load = LOADERS[lang];
  if (!load) return Promise.resolve([]);
  let p = cache.get(lang);
  if (!p) cache.set(lang, (p = load()));
  return p;
}

/** Kinds that have a language mode (the rest are plain text). */
export const hasLanguage = (lang: Lang): boolean => lang in LOADERS;
