/** The width of the AI chat panel: dragged by the person, kept in localStorage `editor.chatWidth`. */
export const CHAT_MIN = 300;
export const CHAT_MAX = 760;
export const CHAT_DEFAULT = 380;
const KEY = "editor.chatWidth";
function read(): number | null { try { const n = Number(localStorage.getItem(KEY)); return Number.isFinite(n) && n > 0 ? n : null; } catch { return null; } }
class ChatWidth {
  px = $state<number | null>(read());
  get width(): number { return this.px ?? CHAT_DEFAULT; }
  set(w: number) {
    this.px = Math.round(Math.min(CHAT_MAX, Math.max(CHAT_MIN, w)));
    try { localStorage.setItem(KEY, String(this.px)); } catch { /* kept for this run only */ }
  }
  reset() { this.px = null; try { localStorage.removeItem(KEY); } catch { /* ignore */ } }
}
export const chatWidth = new ChatWidth();
