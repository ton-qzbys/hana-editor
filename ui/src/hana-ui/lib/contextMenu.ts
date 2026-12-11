/** The one right-click menu of an app (molecules/ContextMenu.svelte, mounted once). The browser's own menu is always turned off;
 *  where nothing is offered, nothing opens. Text fields get cut / copy / paste / select all from here; an app adds its own rows
 *  with `addMenuSource` (a function that looks at what was clicked and returns rows, or nothing). */
export interface MenuItem {
  id: string;
  label: string;
  run: () => void | Promise<void>;
  /** Greyed rows say why (taste 13). */
  disabledReason?: string | null;
  /** A thin line before this row. */
  separatorBefore?: boolean;
}
export interface MenuTarget {
  /** The element that was right-clicked. */
  el: Element | null;
  /** Text selected on the page or in the field. */
  selection: string;
}
export type MenuSource = (t: MenuTarget) => MenuItem[] | null | undefined;

const sources: MenuSource[] = [];
/** Adds rows for some targets; returns the function that takes them away again. App sources come before the field rows. */
export function addMenuSource(s: MenuSource): () => void {
  sources.unshift(s);
  return () => { const i = sources.indexOf(s); if (i >= 0) sources.splice(i, 1); };
}

export interface FieldWords { cut: string; copy: string; paste: string; selectAll: string }

const NOT_TEXT = ["checkbox", "radio", "range", "color", "file", "button", "submit"];
/** The text field under the pointer, if any. */
export function fieldOf(el: Element | null): HTMLInputElement | HTMLTextAreaElement | null {
  const f = el?.closest("input, textarea") as HTMLInputElement | HTMLTextAreaElement | null;
  if (!f) return null;
  return f instanceof HTMLInputElement && NOT_TEXT.includes(f.type) ? null : f;
}

/** Which of the four field rows apply: a password never offers cut or copy. Pure, so it is tested without a page. */
export function fieldActions(f: { readOnly?: boolean; disabled?: boolean; type?: string }, selection: string): (keyof FieldWords)[] {
  const out: (keyof FieldWords)[] = [];
  const editable = !f.readOnly && !f.disabled;
  const secret = f.type === "password";
  if (editable && selection && !secret) out.push("cut");
  if (selection && !secret) out.push("copy");
  if (editable) out.push("paste");
  out.push("selectAll");
  return out;
}

export async function copyText(text: string): Promise<void> {
  try { await navigator.clipboard.writeText(text); } catch { /* the webview refused */ }
}
function typeIntoField(el: HTMLInputElement | HTMLTextAreaElement, text: string) {
  const s = el.selectionStart ?? el.value.length;
  const e = el.selectionEnd ?? s;
  el.setRangeText(text, s, e, "end");
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Every row for this target: app rows first, then the field rows or "Copy" for a selection. */
export function menuItems(t: MenuTarget, words: FieldWords): MenuItem[] {
  const out: MenuItem[] = [];
  for (const s of sources) { const rows = s(t); if (rows?.length) out.push(...rows); }
  const f = fieldOf(t.el);
  if (f) {
    const sel = f.value.slice(f.selectionStart ?? 0, f.selectionEnd ?? 0);
    const acts = fieldActions(f, sel);
    acts.forEach((a, i) => out.push({
      id: `field.${a}`, label: words[a], separatorBefore: i === 0 && out.length > 0,
      run: async () => {
        f.focus();
        if (a === "copy") await copyText(sel);
        else if (a === "cut") { await copyText(sel); typeIntoField(f, ""); }
        else if (a === "paste") { try { typeIntoField(f, await navigator.clipboard.readText()); } catch { /* clipboard read refused */ } }
        else f.select();
      },
    }));
  } else if (t.selection && !out.some((r) => r.id === "copy")) {
    out.push({ id: "copy", label: words.copy, separatorBefore: out.length > 0, run: () => copyText(t.selection) });
  }
  return out;
}
