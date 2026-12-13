/** Review-1 mock only: a tiny Java/TS colourer for the static code in the mock scenes (the real app uses CodeMirror). */
const KW = new Set(["public", "private", "protected", "class", "return", "new", "final", "import", "package", "void", "static", "if", "else", "throw", "extends", "implements", "record", "var", "null", "true", "false", "this", "interface", "const", "function", "export", "from"]);
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** `marks` maps an identifier to an extra class (an error underline, a Ctrl link, a search hit). */
export function hl(line: string, marks: Record<string, string> = {}): string {
  const re = /(\/\/.*$)|("(?:[^"\\]|\\.)*")|(@[A-Za-z]+)|([A-Za-z_][A-Za-z0-9_]*)(\()?|(\d+)/g;
  let out = "";
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(line))) {
    out += esc(line.slice(last, m.index));
    last = m.index + m[0].length;
    const [all, com, str, ann, id, call, num] = m;
    const extra = id && marks[id] ? ` ${marks[id]}` : "";
    if (com) out += `<i class="sx-c">${esc(com)}</i>`;
    else if (str) out += `<i class="sx-s">${esc(str)}</i>`;
    else if (ann) out += `<i class="sx-a">${esc(ann)}</i>`;
    else if (num) out += `<i class="sx-n">${num}</i>`;
    else if (id && KW.has(id)) out += `<i class="sx-k">${id}</i>${call ?? ""}`;
    else if (id && call) out += `<i class="sx-f${extra}">${id}</i>(`;
    else if (id && /^[A-Z]/.test(id)) out += `<i class="sx-t${extra}">${id}</i>`;
    else if (id) out += extra ? `<i class="${extra.trim()}">${id}</i>` : esc(id);
    else out += esc(all);
  }
  return out + esc(line.slice(last));
}
