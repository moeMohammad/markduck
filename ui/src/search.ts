// Searching text that is spread over many nodes. No DOM here beyond the shape of a text node.

/** Ends a block. Never part of a query, so a match cannot run from one block into the next. */
export const BREAK = "\u0000";

/** Lower case, with every kind of white space as a plain space. Length is unchanged, so offsets stay valid. */
export function fold(text: string): string {
  let lower = text.toLowerCase();
  // A few letters, such as İ, grow when lowered. Leave those as they are.
  if (lower.length !== text.length) {
    lower = Array.from(text, (char) => (char.toLowerCase().length === char.length ? char.toLowerCase() : char)).join("");
  }
  return lower.replace(/[\s\u00a0]/g, " ");
}

/** Start offsets of all matches, not overlapping. Both arguments must be folded. */
export function findAll(text: string, query: string): number[] {
  const found: number[] = [];
  if (!query) return found;
  for (let at = text.indexOf(query); at >= 0; at = text.indexOf(query, at + query.length)) found.push(at);
  return found;
}

/** Index of the last item that is not above `value` in a sorted list, or -1. */
export function lastAtMost(sorted: ArrayLike<number>, value: number): number {
  let low = 0;
  let high = sorted.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (sorted[middle]! <= value) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}
