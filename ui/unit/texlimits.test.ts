import { expect, test } from "vitest";
import { definesMacros, expansions, isTooMuch } from "../src/texlimits";

test("commands that define others are recognized, similar names are not", () => {
  for (const tex of ["\\def\\a{x}", "\\gdef\\a1", "\\let\\a=b", "\\newcommand{\\a}{x}", "\\global\\a", "\\futurelet\\a"]) {
    expect(definesMacros(tex), tex).toBe(true);
  }
  for (const tex of ["\\left( x \\right)", "x \\leq y", "\\definecolor", "\\letter", "def"]) {
    expect(definesMacros(tex), tex).toBe(false);
  }
});

test("the length that is too long depends on it", () => {
  expect(expansions("x")).toBe(1000);
  expect(expansions("\\def\\a{x}\\a")).toBe(100);
  expect(expansions(`\\def\\a{${"x".repeat(392)}}`)).toBe(50);
  expect(isTooMuch("x".repeat(20_000))).toBe(false);
  expect(isTooMuch("x".repeat(20_001))).toBe(true);
  expect(isTooMuch(`\\def\\a{x}${"\\a".repeat(100)}`)).toBe(false);
  expect(isTooMuch(`\\def\\a{${"x".repeat(1000)}}${"\\a".repeat(500)}`)).toBe(true);
});

test("deep nesting is too much, many groups in a row are not", () => {
  expect(isTooMuch(`${"\\frac{1}{".repeat(101)}x${"}".repeat(101)}`)).toBe(true);
  expect(isTooMuch(`${"\\left(".repeat(101)}x${"\\right)".repeat(101)}`)).toBe(true);
  expect(isTooMuch("\\left( \\frac{1}{x} \\right) \\{ ".repeat(300))).toBe(false);
});
