import { expect, test } from "vitest";
import { align, pair, similarity } from "../src/align";

test("an inserted block leaves the others matched", () => {
  expect(align(["a", "b", "c"], ["a", "x", "b", "c"])).toEqual([0, -1, 1, 2]);
});

test("removal, replacement and repeated blocks", () => {
  expect(align(["a", "b", "c"], ["a", "c"])).toEqual([0, 2]);
  expect(align(["a", "b", "c"], ["a", "x", "c"])).toEqual([0, -1, 2]);
  expect(align(["-", "a", "-", "b", "-"], ["-", "b", "-"])).toEqual([0, 3, 4]);
});

test("empty lists", () => {
  expect(align([], ["a"])).toEqual([-1]);
  expect(align(["a"], [])).toEqual([]);
});

test("huge changes stay fast and matches only move forward", () => {
  const old = Array.from({ length: 5000 }, (_, i) => `old ${i}`);
  const next = old.map((text, i) => (i % 3 ? text : `new ${i}`));
  next.unshift("first");
  next.push("last");
  old.unshift("a");
  old.push("z");
  const started = performance.now();
  const matched = align(old, next).filter((i) => i >= 0);
  expect(performance.now() - started).toBeLessThan(500);
  expect(matched.length).toBeGreaterThan(3000);
  expect(matched).toEqual([...matched].sort((a, b) => a - b));
});

test("an edited paragraph is paired with itself, not with a new one before it", () => {
  const old = ["The tide turns at noon today.", "Bring the charts and the compass."];
  const next = ["Something entirely new.", "The tide turns at one today.", "Bring the charts and a compass."];
  expect(pair(old, next, () => true)).toEqual([-1, 0, 1]);
});

test("only blocks of the same kind are paired", () => {
  expect(pair(["abc"], ["abd"], () => false)).toEqual([-1]);
});

test("similarity", () => {
  expect(similarity("abcd", "abcd")).toBe(1);
  expect(similarity("abcd", "abXd")).toBe(0.75);
  expect(similarity("", "x")).toBe(0);
});
