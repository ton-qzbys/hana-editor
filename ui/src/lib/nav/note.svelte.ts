/** The small note that says why a navigation key or click did nothing, drawn at the pointer (or at the cursor for a key). One at a
 *  time; it goes away after a few seconds, on the next key or click. Nothing in the code area is ever silent. */
class NavNote {
  note = $state<{ x: number; y: number; text: string; n: number } | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;
  private n = 0;

  show(x: number, y: number, text: string, seconds = 6) {
    clearTimeout(this.timer);
    this.note = { x, y, text, n: ++this.n };
    this.timer = setTimeout(() => this.hide(), seconds * 1000);
  }
  hide() { clearTimeout(this.timer); this.note = null; }
}
export const navNote = new NavNote();
