/** What kind of file a name is: the language mode, the one-letter badge of the tree and the badge's tone. */
export type Lang = "java" | "typescript" | "javascript" | "html" | "css" | "json" | "yaml" | "properties" | "env" | "markdown" | "gradle" | "text";

const BY_EXT: Record<string, Lang> = {
  java: "java", ts: "typescript", tsx: "typescript", js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript",
  html: "html", htm: "html", css: "css", json: "json", yml: "yaml", yaml: "yaml", properties: "properties", md: "markdown",
  gradle: "gradle", kts: "gradle",
};

export function langOf(name: string): Lang {
  const base = name.split("/").pop() ?? name;
  if (base === ".env" || base.startsWith(".env.")) return "env";
  const ext = base.includes(".") ? base.split(".").pop()!.toLowerCase() : "";
  return BY_EXT[ext] ?? "text";
}

/** The one-letter badge in the tree and the tab (J for Java, P for properties...). */
const BADGE: Record<Lang, string> = { java: "J", typescript: "T", javascript: "J", html: "H", css: "C", json: "{", yaml: "Y", properties: "P", env: "E", markdown: "M", gradle: "G", text: "·" };
export const badgeOf = (name: string): string => BADGE[langOf(name)];

export const baseName = (path: string): string => path.split("/").pop() ?? path;
export const dirName = (path: string): string => path.split("/").slice(0, -1).join("/");

/** The encodings the core reads and writes (`textio.rs`), in the order of the status-bar menu. */
export const ENCODINGS = ["UTF-8", "UTF-8 BOM", "UTF-16 LE", "UTF-16 BE", "windows-1252", "windows-874"] as const;
