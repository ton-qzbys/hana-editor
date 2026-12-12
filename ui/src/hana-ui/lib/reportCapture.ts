/** The picture of "Report a problem": the app's own document only (html-to-image draws the page; nothing of the screen is read,
 *  so no screen-recording permission is asked on the Mac). Cover boxes are burned into the pixels before it leaves this file. */

/** A cover box as fractions (0..1) of the picture, so it stays right at any preview size. */
export interface CoverBox { x: number; y: number; w: number; h: number }

export const MAX_PICTURE_BYTES = 6 * 1024 * 1024;
/** Marks what the picture must leave out (the report dialog, the toasts). */
export const REPORT_IGNORE = "data-report-ignore";

/** The page as a PNG. html-to-image is loaded only now (it is big and rarely used). Throws when the page cannot be drawn. */
export async function captureApp(root: HTMLElement = document.documentElement): Promise<Blob> {
  const { toBlob } = await import("html-to-image");
  const w = root.clientWidth, h = root.clientHeight;
  const blob = await toBlob(root, {
    width: w, height: h, pixelRatio: 1, cacheBust: false,
    backgroundColor: getComputedStyle(document.body).backgroundColor,
    filter: (n) => !(n instanceof HTMLElement && n.hasAttribute(REPORT_IGNORE)),
  });
  if (!blob) throw new Error("capture failed");
  return blob;
}

/** Black boxes burned into the picture; under 6 MB (it is made smaller step by step when it is bigger). */
export async function burnBoxes(picture: Blob, boxes: CoverBox[]): Promise<Blob> {
  const bmp = await createImageBitmap(picture);
  let scale = 1;
  for (let i = 0; i < 5; i++) {
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(bmp.width * scale));
    c.height = Math.max(1, Math.round(bmp.height * scale));
    const g = c.getContext("2d");
    if (!g) throw new Error("no canvas");
    g.drawImage(bmp, 0, 0, c.width, c.height);
    g.fillStyle = "#000";
    for (const b of boxes) g.fillRect(Math.floor(b.x * c.width), Math.floor(b.y * c.height), Math.ceil(b.w * c.width), Math.ceil(b.h * c.height));
    const out = await new Promise<Blob | null>((r) => c.toBlob(r, "image/png"));
    if (out && out.size <= MAX_PICTURE_BYTES) return out;
    scale *= 0.75;
  }
  throw new Error("picture too big");
}

/** A box from two corner points of a drag (any direction), clamped to the picture. */
export function boxFromDrag(x1: number, y1: number, x2: number, y2: number): CoverBox {
  const c = (v: number) => Math.min(1, Math.max(0, v));
  const [a, b] = [c(Math.min(x1, x2)), c(Math.max(x1, x2))];
  const [d, e] = [c(Math.min(y1, y2)), c(Math.max(y1, y2))];
  return { x: a, y: d, w: b - a, h: e - d };
}
