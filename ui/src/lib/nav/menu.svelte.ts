/** A small pick-one menu over the code (quick fixes): where to draw it and what each line does. */
export interface NavMenuItem { label: string; hint?: string; run: () => void | Promise<void> }
class NavMenu {
  open = $state<{ x: number; y: number; items: NavMenuItem[] } | null>(null);
  show(x: number, y: number, items: NavMenuItem[]) { this.open = { x, y, items }; }
  hide() { this.open = null; }
}
export const navMenu = new NavMenu();
