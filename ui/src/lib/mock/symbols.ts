import type { CodeAction, DocSymbol, HierarchyDirection, HierarchyItem, Location } from "../contract";

/** Symbols of a demo Java file found by a light scan: the class, then its methods (the mock has no helper). */
export function mockSymbols(path: string, text: string): DocSymbol[] {
  if (!path.endsWith(".java")) return [];
  const lines = text.split("\n");
  const out: DocSymbol[] = [];
  let cls = -1;
  lines.forEach((l, i) => {
    const c = l.match(/^(public\s+)?(final\s+)?(class|interface|enum|record)\s+(\w+)/);
    if (c) { cls = out.length; out.push({ name: c[4], kind: c[3] === "interface" ? "interface" : "class", detail: null, depth: 0, start_line: i, line: i, col: l.indexOf(c[4]), end_line: lines.length - 1, end_col: 1 }); return; }
    const m = cls >= 0 && l.match(/^\s{2,4}(public|private|protected)?\s*(static\s+)?[\w<>\[\], ?]+\s+(\w+)\s*\([^;]*$/);
    if (m && !/\b(new|return|else|if|for|while)\b/.test(l)) {
      let end = i; let depth = 0; let seen = false;
      for (let j = i; j < lines.length; j++) { for (const ch of lines[j]) { if (ch === "{") { depth++; seen = true; } else if (ch === "}") depth--; } if (seen && depth <= 0) { end = j; break; } }
      out.push({ name: m[3], kind: "method", detail: null, depth: 1, start_line: i, line: i, col: l.indexOf(m[3] + "("), end_line: end, end_col: 3 });
    }
  });
  return out;
}

const wordAt = (text: string, line: number, col: number): string => {
  const l = text.split("\n")[line] ?? "";
  return [...l.matchAll(/[A-Za-z_$][\w$]*/g)].find((m) => m.index! <= col && col <= m.index! + m[0].length)?.[0] ?? "";
};

export const implementation = (text: string, path: string, line: number, col: number): Location[] =>
  path.endsWith(".java") && wordAt(text, line, col) ? [{ path: "src/main/java/com/acme/order/service/OrderService.java", line: 12, col: 13 }] : [];

export const codeActions = (text: string, path: string, line: number): CodeAction[] =>
  path.endsWith(".java") && (line === 24 || text.split("\n")[line]?.includes("List<"))
    ? [{ title: "Import java.util.List", kind: "quickfix", preferred: true, edits: { files: [{ path, edits: [{ line: 1, col: 0, end_line: 1, end_col: 0, new_text: "import java.util.List;\n" }] }] } }]
    : [];

export const hierarchy = (text: string, path: string, line: number, col: number, direction: HierarchyDirection): HierarchyItem[] =>
  (direction === "incoming" || direction === "subtypes") && wordAt(text, line, col)
    ? [{ name: "OrderController.create", detail: "OrderController", kind: "method", path: "src/main/java/com/acme/order/api/OrderController.java", line: 30, col: 14 }]
    : [];
