/** What the explorer draws for a file or folder: one kind, its short mark and the colour it borrows from the theme's code colours
 *  (`--c-syn-*`, so a file icon always matches the code beside it). Own icon set: a coloured tile with a mark, not a vendor pack. */
export type IconKind =
  | "java" | "ts" | "tsx" | "js" | "jsx" | "json" | "yaml" | "md" | "gradle" | "properties" | "env" | "docker" | "xml" | "sql" | "html"
  | "css" | "svg" | "image" | "text" | "folder";

/** The mark inside the tile (two characters at most). */
export const MARK: Record<IconKind, string> = {
  java: "Jv", ts: "TS", tsx: "TX", js: "JS", jsx: "JX", json: "{}", yaml: "Ym", md: "Md", gradle: "Gr", properties: "Pr", env: "En",
  docker: "Dk", xml: "<>", sql: "Sq", html: "<>", css: "#", svg: "Sv", image: "Im", text: "", folder: "",
};
/** The theme colour a kind takes. */
export const TONE: Record<IconKind, string> = {
  java: "var(--c-syn-annotation)", ts: "var(--c-syn-function)", tsx: "var(--c-syn-function)", js: "var(--c-syn-type)", jsx: "var(--c-syn-type)",
  json: "var(--c-syn-number)", yaml: "var(--c-syn-property)", md: "var(--c-syn-string)", gradle: "var(--c-syn-string)", properties: "var(--c-syn-comment)",
  env: "var(--c-syn-number)", docker: "var(--c-syn-function)", xml: "var(--c-syn-keyword)", sql: "var(--c-syn-type)", html: "var(--c-syn-keyword)",
  css: "var(--c-syn-function)", svg: "var(--c-syn-annotation)", image: "var(--c-syn-string)", text: "var(--c-text-faint)", folder: "var(--c-text-muted)",
};

const BY_EXT: Record<string, IconKind> = {
  java: "java", ts: "ts", mts: "ts", cts: "ts", tsx: "tsx", js: "js", mjs: "js", cjs: "js", jsx: "jsx", json: "json", jsonc: "json", yml: "yaml", yaml: "yaml",
  md: "md", mdx: "md", gradle: "gradle", kts: "gradle", properties: "properties", xml: "xml", sql: "sql", html: "html", htm: "html", css: "css", scss: "css",
  svg: "svg", png: "image", jpg: "image", jpeg: "image", gif: "image", webp: "image", ico: "image",
};

export function iconKind(name: string): IconKind {
  const base = name.split("/").pop() ?? name;
  const lower = base.toLowerCase();
  if (lower === ".env" || lower.startsWith(".env.")) return "env";
  if (lower === "dockerfile" || lower.startsWith("dockerfile.") || lower === "docker-compose.yml" || lower === "docker-compose.yaml" || lower === "compose.yaml") return "docker";
  if (lower === "gradlew" || lower === "gradlew.bat") return "gradle";
  const ext = lower.includes(".") ? lower.split(".").pop()! : "";
  return BY_EXT[ext] ?? "text";
}

/** A test file by the usual names: `FooTest.java`, `foo.test.ts`, `foo.spec.tsx`, `foo_test.go`, anything under a `test`/`__tests__` folder. */
export function isTestFile(path: string): boolean {
  const base = path.split("/").pop() ?? path;
  if (/(Tests?|IT)\.(java|kt)$/.test(base) || /\.(test|spec)\.[cm]?[jt]sx?$/.test(base) || /_test\.\w+$/.test(base)) return true;
  return /(^|\/)(__tests__|src\/test)\//.test(path);
}

/** Folders with a meaning get their own colour; build output and downloaded packages are dimmed (still readable, clearly "not mine"). */
export type FolderRole = "source" | "test" | "resources" | "output" | "plain";
export function folderRole(name: string): FolderRole {
  switch (name) {
    case "src": case "main": case "java": case "app": case "pages": case "components": case "lib": return "source";
    case "test": case "tests": case "__tests__": case "e2e": return "test";
    case "resources": case "public": case "static": case "assets": case "config": return "resources";
    case "build": case "out": case "target": case "dist": case "node_modules": case ".gradle": case ".next": case ".idea": return "output";
    default: return "plain";
  }
}
export const FOLDER_TONE: Record<FolderRole, string> = {
  source: "var(--c-syn-function)", test: "var(--c-syn-string)", resources: "var(--c-syn-number)", output: "var(--c-text-faint)", plain: "var(--c-text-muted)",
};
