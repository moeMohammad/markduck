import { expect, test } from "vitest";
import { findAll, fold, lastAtMost } from "../src/search";

test("folding keeps the length, whatever the letters", () => {
  for (const text of ["Hello", "İstanbul", "Straße", "ΑΣ", "👋🏽 Wave", "a\tb\nc\u00a0d"]) {
    expect(fold(text)).toHaveLength(text.length);
  }
  expect(fold("A\nB\u00a0C")).toBe("a b c");
});

test("matches do not overlap", () => {
  expect(findAll("aaaa", "aa")).toEqual([0, 2]);
  expect(findAll("abc", "")).toEqual([]);
  expect(findAll("abc", "d")).toEqual([]);
});

test("binary search", () => {
  expect([0, 4, 5, 9, 100].map((n) => lastAtMost([0, 5, 10], n))).toEqual([0, 0, 1, 1, 2]);
  expect(lastAtMost([3], 1)).toBe(-1);
});
