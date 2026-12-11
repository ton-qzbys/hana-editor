import type { CommandInfo, FileHit, ReplaceChange, ReplacePreview, ReplaceRequest, SymbolHit, TextHit, TextSearchRequest } from "../contract";
import { FILES } from "./demo";

/** The browser mock of lane L2: the same answers the core gives, worked out in JavaScript over the demo project (a simpler fuzzy
 *  scorer, the same toggles, the same replace rules: line by line, `$1` groups with Regex). */
const fail = (kind: string, detail?: string) => Promise.reject({ kind, detail });

export function fuzzy(query: string, text: string): { score: number; matched: number[] } | null {
  const q = [...query.toLowerCase().replace(/\s+/g, "")];
  if (!q.length) return { score: 0, matched: [] };
  const t = [...text];
  const lower = t.map((c) => c.toLowerCase());
  const nameStart = text.lastIndexOf("/") + 1;
  // try to start the match inside the file name first, then anywhere
  for (const from of [nameStart, 0]) {
    const matched: number[] = [];
    let at = from;
    for (const ch of q) {
      const i = lower.indexOf(ch, at);
      if (i < 0) { matched.length = 0; break; }
      matched.push(i); at = i + 1;
    }
    if (matched.length === q.length) {
      let score = from === nameStart ? 40 : 0;
      matched.forEach((m, k) => {
        if (k && m === matched[k - 1] + 1) score += 6;
        if (m === 0 || "/._-".includes(t[m - 1]) || (t[m - 1] === t[m - 1].toLowerCase() && t[m] !== t[m].toLowerCase())) score += 8;
        if (m >= nameStart) score += 3;
      });
      return { score: score - Math.floor(t.length / 8), matched };
    }
  }
  return null;
}

const allFiles = (): string[] => Object.keys(FILES).sort();

export const searchFiles = async (query: string, limit: number): Promise<FileHit[]> => {
  const files = allFiles();
  if (!query.trim()) return files.slice(0, limit || 50).map((path) => ({ path, score: 0, matched: [] }));
  return files.flatMap((path) => { const f = fuzzy(query, path); return f ? [{ path, score: f.score, matched: f.matched }] : []; })
    .sort((a, b) => b.score - a.score || a.path.length - b.path.length).slice(0, limit || 50);
};

function pattern(r: TextSearchRequest): RegExp {
  let p = r.regex ? r.query : r.query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  if (r.whole_word) p = `\\b(?:${p})\\b`;
  try { return new RegExp(p, r.match_case ? "u" : "iu"); } catch { throw { kind: "bad_pattern", detail: "invalid" }; }
}
const glob = (spec: string | null): RegExp | null => {
  const parts = (spec ?? "").split(",").map((s) => s.trim()).filter(Boolean);
  if (!parts.length) return null;
  const one = (g: string) => {
    const dir = g.endsWith("/") ? g + "**" : g;
    const body = dir.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*\*/g, "\u0000").replace(/\*/g, "[^/]*").replace(/\u0000/g, ".*").replace(/\?/g, "[^/]");
    return g.includes("/") ? `^${body}$` : `(^|/)${body}$`;
  };
  return new RegExp(parts.map(one).join("|"));
};
const pick = (r: TextSearchRequest): string[] => {
  const inc = glob(r.include), exc = glob(r.exclude);
  return allFiles().filter((f) => (!inc || inc.test(f)) && (!exc || !exc.test(f)));
};

export const searchText = async (r: TextSearchRequest): Promise<TextHit[]> => {
  if (!r.query) return [];
  let re: RegExp;
  try { re = pattern(r); } catch (e) { return Promise.reject(e); }
  const out: TextHit[] = [];
  const limit = r.limit || 1000;
  for (const path of pick(r)) {
    const lines = FILES[path].split("\n");
    for (let i = 0; i < lines.length && out.length < limit; i++) {
      const m = re.exec(lines[i]);
      if (m) out.push({ path, line: i + 1, col: m.index + 1, text: lines[i].slice(0, 400) });
    }
  }
  return out;
};

const rep = (re: RegExp, line: string, to: string, expand: boolean) => (expand ? line.replace(new RegExp(re.source, re.flags + "g"), to) : line.replace(new RegExp(re.source, re.flags + "g"), () => to));
const changesOf = (re: RegExp, text: string, to: string, expand: boolean): ReplaceChange[] => text.split("\n").flatMap((l, i) => {
  if (!re.test(l)) return [];
  const after = rep(re, l, to, expand);
  return after === l ? [] : [{ line: i + 1, before: l, after }];
});

export const replacePreview = async (r: ReplaceRequest): Promise<ReplacePreview> => {
  const re = pattern(r.search);
  const only = r.paths ? new Set(r.paths) : null;
  return { files: pick(r.search).filter((p) => !only || only.has(p)).flatMap((path) => { const changes = changesOf(re, FILES[path], r.replacement, r.search.regex); return changes.length ? [{ path, changes }] : []; }) };
};

const undo = new Map<string, Record<string, string>>();
export const replaceApply = async (r: ReplaceRequest): Promise<string> => {
  const re = pattern(r.search);
  const only = r.paths ? new Set(r.paths) : null;
  const before: Record<string, string> = {};
  for (const path of pick(r.search)) {
    if (only && !only.has(path)) continue;
    const text = FILES[path];
    const next = text.split("\n").map((l) => rep(re, l, r.replacement, r.search.regex)).join("\n");
    if (next !== text) { before[path] = text; FILES[path] = next; }
  }
  const token = `replace-${undo.size + 1}`;
  undo.set(token, before);
  return token;
};
export const undoReplace = async (token: string): Promise<void> => {
  const b = undo.get(token);
  if (!b) return fail("not_found", "engine.undoGone");
  Object.assign(FILES, b);
  undo.delete(token);
};

const TYPE = /^\s*(?:@\w+(?:\([^)]*\))?\s+)*(?:(?:public|protected|private|abstract|final|static|sealed)\s+)*(class|interface|enum|record)\s+(\w+)/;
const METHOD = /^\s+(?:(?:public|protected|private|static|final|abstract|synchronized|default)\s+)*(?:<[^>]+>\s+)?([\w.]+(?:<[^>]*>)?(?:\[\])*)\s+(\w+)\s*\(/;
export const searchSymbols = async (query: string, limit: number): Promise<SymbolHit[]> => {
  const all: SymbolHit[] = [];
  for (const path of allFiles().filter((p) => p.endsWith(".java"))) {
    FILES[path].split("\n").forEach((l, i) => {
      const t = TYPE.exec(l);
      if (t) { all.push({ name: t[2], kind: t[1], path, line: i + 1 }); return; }
      const m = METHOD.exec(l);
      if (m && !["return", "new", "else", "throw"].includes(m[1]) && !["if", "for", "while", "switch", "catch"].includes(m[2])) all.push({ name: m[2], kind: "method", path, line: i + 1 });
    });
  }
  if (!query) return all.slice(0, limit || 50);
  return all.flatMap((s) => { const f = fuzzy(query, s.name); return f ? [{ s, score: f.score }] : []; }).sort((a, b) => b.score - a.score).slice(0, limit || 50).map((x) => x.s);
};

const LIST: [string, string[]][] = [
  ["open_file", ["Mod+P"]], ["search_everywhere", ["Shift+Shift"]], ["search_text", ["Mod+Shift+F"]], ["go_to_symbol", ["Mod+T"]], ["command_palette", ["Mod+Shift+P"]],
  ["replace_in_file", ["Mod+H"]], ["replace_in_project", ["Mod+Shift+H"]], ["save", ["Mod+S"]], ["close_tab", ["Mod+W"]], ["toggle_sidebar", ["Mod+B"]],
  ["toggle_bottom_panel", ["Mod+J"]], ["open_settings", ["Mod+,"]], ["show_files", ["Mod+Shift+E"]],
];
export const listCommands = async (): Promise<CommandInfo[]> => LIST.map(([id, keys]) => ({ id, label: `command.${id}`, keys }));
