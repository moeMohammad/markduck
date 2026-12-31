import { expect, test } from "vitest";
import { destination, splitDestination } from "../src/destination";

const parts = (href: string) => Object.values(splitDestination(destination(href)));

test("the end of the host stays whole, whatever stands before it", () => {
  const long = `https://accounts.google.com.${"a".repeat(60)}.b.evil.test/login`;
  expect(parts(long)).toEqual([
    `https://accounts.google.com.${"a".repeat(46)}`, `${"a".repeat(14)}.b.evil.test`, "/login",
  ]);
  expect(parts("https://www.example.com@evil.test/x")).toEqual(["https://www.example.com@", "evil.test", "/x"]);
  expect(parts("http://example.com:8080?q")).toEqual(["http://", "example.com:8080", "/?q"]);
});

test("the parts add up to the destination", () => {
  for (const href of ["https://a.test/b?c=https://d.test/#e", "mailto:a@b.test", "docs/a b.md", "#x", "https://"]) {
    expect(parts(href).join("")).toBe(destination(href));
  }
});
