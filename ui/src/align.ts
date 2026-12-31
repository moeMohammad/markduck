// Pure matching of two lists of serialized blocks: which old block is which new one.

/** For each item of `next`, the index in `previous` it is identical to, or -1. Indices only grow. */
export function align(previous: string[], next: string[]): number[] {
  const result = new Array<number>(next.length).fill(-1);
  let start = 0;
  let oldEnd = previous.length;
  let newEnd = next.length;
  while (start < oldEnd && start < newEnd && previous[start] === next[start]) result[start] = start++;
  while (oldEnd > start && newEnd > start && previous[oldEnd - 1] === next[newEnd - 1]) {
    result[--newEnd] = --oldEnd;
  }

  const rows = oldEnd - start;
  const columns = newEnd - start;
  if (!rows || !columns) return result;

  if (rows * columns > 4_000_000) {
    // Two big rewrites at once. Matching in order is enough; an exact answer would take seconds.
    const places = new Map<string, number[]>();
    for (let i = oldEnd - 1; i >= start; i--) {
      const list = places.get(previous[i]!);
      if (list) list.push(i);
      else places.set(previous[i]!, [i]);
    }
    let from = start;
    for (let j = start; j < newEnd; j++) {
      const list = places.get(next[j]!);
      while (list?.length && list[list.length - 1]! < from) list.pop();
      if (list?.length) {
        result[j] = list.pop()!;
        from = result[j]! + 1;
      }
    }
    return result;
  }

  // Longest common subsequence.
  const width = columns + 1;
  const table = new Uint32Array((rows + 1) * width);
  for (let i = rows - 1; i >= 0; i--) {
    for (let j = columns - 1; j >= 0; j--) {
      table[i * width + j] =
        previous[start + i] === next[start + j]
          ? table[(i + 1) * width + j + 1]! + 1
          : Math.max(table[(i + 1) * width + j]!, table[i * width + j + 1]!);
    }
  }
  for (let i = 0, j = 0; i < rows && j < columns; ) {
    if (previous[start + i] === next[start + j]) result[start + j++] = start + i++;
    else if (table[(i + 1) * width + j]! >= table[i * width + j + 1]!) i++;
    else j++;
  }
  return result;
}

/** How much of two texts is shared at both ends, 0 to 1. Edits are usually in one place. */
export function similarity(a: string, b: string): number {
  const short = Math.min(a.length, b.length);
  const long = Math.max(a.length, b.length);
  if (!long) return 1;
  let head = 0;
  while (head < short && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < short - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  return (head + tail) / long;
}

/**
 * Pairs changed blocks between two unchanged ones, so an edited paragraph is edited in place and
 * is not mistaken for a new paragraph inserted before it. Returns old indices for `next`, or -1.
 */
export function pair(previous: string[], next: string[], compatible: (i: number, j: number) => boolean): number[] {
  const rows = previous.length;
  const columns = next.length;
  const result = new Array<number>(columns).fill(-1);
  if (!rows || !columns) return result;
  if (rows * columns > 900) {
    for (let i = 0, j = 0; i < rows && j < columns; i++, j++) if (compatible(i, j)) result[j] = i;
    return result;
  }
  const width = columns + 1;
  const best = new Float64Array((rows + 1) * width);
  const score = new Float64Array(rows * columns);
  for (let i = rows - 1; i >= 0; i--) {
    for (let j = columns - 1; j >= 0; j--) {
      const alike = compatible(i, j) ? similarity(previous[i]!, next[j]!) : 0;
      // Even unrelated blocks of one kind may pair up if nothing better is there.
      score[i * columns + j] = alike > 0.35 ? alike : alike * 0.01;
      best[i * width + j] = Math.max(
        best[(i + 1) * width + j]!,
        best[i * width + j + 1]!,
        best[(i + 1) * width + j + 1]! + score[i * columns + j]!,
      );
    }
  }
  for (let i = 0, j = 0; i < rows && j < columns; ) {
    const here = score[i * columns + j]!;
    if (here > 0 && best[i * width + j] === best[(i + 1) * width + j + 1]! + here) result[j++] = i++;
    else if (best[i * width + j] === best[(i + 1) * width + j]) i++;
    else j++;
  }
  return result;
}
