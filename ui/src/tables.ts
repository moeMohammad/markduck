/** Longer than names in ordinary code; mostly addresses, hashes and paths. */
const LONG_WORD = /[^\s]{33,}/;

/** Table cells do not break words, or columns would shrink below them. These cells have to. */
export function markLongWords(root: ParentNode): void {
  for (const cell of root.querySelectorAll("td, th")) {
    if (LONG_WORD.test(cell.textContent!)) cell.classList.add("is-long");
  }
}
