/** The few Markdown shapes an AI answer needs: fenced code blocks, paragraphs, and `inline code`. Nothing else is interpreted and
 *  nothing is ever put into the page as HTML: the parts are drawn as plain text nodes. Works on a half-written answer too (an
 *  unclosed fence is a code block that is still growing). */

export type CodeBlock = { kind: "code"; lang: string; code: string };
export type TextBlock = { kind: "text"; parts: { code: boolean; text: string }[] };
export type Piece = CodeBlock | TextBlock;

function inline(line: string): TextBlock["parts"] {
  return line.split("`").map((text, i) => ({ code: i % 2 === 1, text })).filter((p) => p.text);
}

export function parse(text: string): Piece[] {
  const out: Piece[] = [];
  const lines = text.split("\n");
  let i = 0;
  let para: string[] = [];
  const flush = () => {
    const joined = para.join("\n").trim();
    if (joined) out.push({ kind: "text", parts: inline(joined) });
    para = [];
  };
  while (i < lines.length) {
    const fence = lines[i].match(/^\s*```\s*([\w+#.-]*)\s*$/);
    if (fence) {
      flush();
      const code: string[] = [];
      i++;
      while (i < lines.length && !/^\s*```\s*$/.test(lines[i])) code.push(lines[i++]);
      i++; // the closing fence (or the end of a half-written answer)
      out.push({ kind: "code", lang: fence[1], code: code.join("\n") });
      continue;
    }
    if (!lines[i].trim()) flush(); else para.push(lines[i]);
    i++;
  }
  flush();
  return out;
}

/** The code of every fenced block in an answer, in order. */
export const codeBlocks = (text: string): string[] => parse(text).filter((p): p is CodeBlock => p.kind === "code").map((p) => p.code);
