/** Moves a popup to <body> so no ancestor (container-type, contain, transform, overflow) can become the containing block
 *  of its `position: fixed` and push it away from its button. */
export function portal(node: HTMLElement) {
  document.body.appendChild(node);
  return { destroy() { node.remove(); } };
}
