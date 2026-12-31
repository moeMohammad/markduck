import { expect, test } from "vitest";
import { definesMacros, expansions, isTooLong } from "../src/texlimits";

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
  expect(isTooLong("x".repeat(20_000))).toBe(false);
  expect(isTooLong("x".repeat(20_001))).toBe(true);
  expect(isTooLong(`\\def\\a{x}${"\\a".repeat(100)}`)).toBe(false);
  expect(isTooLong(`\\def\\a{${"x".repeat(1000)}}${"\\a".repeat(500)}`)).toBe(true);
});
