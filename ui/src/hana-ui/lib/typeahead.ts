/** Type-to-find in a list: the index of the first label that starts with `typed` (case-insensitive), looking from the row after `from`
 *  when one letter is typed again and again (so "a a" walks through the rows starting with a), else from the top. -1 when none. */
export function nextByTyping(labels: string[], typed: string, from: number): number {
  const q = typed.toLocaleLowerCase();
  if (!q) return -1;
  const same = q.length > 1 && [...q].every((c) => c === q[0]);
  const key = same ? q[0] : q;
  const start = same ? from + 1 : 0;
  for (let k = 0; k < labels.length; k++) {
    const i = (start + k) % labels.length;
    if (labels[i].toLocaleLowerCase().startsWith(key)) return i;
  }
  return -1;
}
