import { expect, test } from "vitest";
import { labels } from "../src/labels";

const file = (path: string) => {
  const parts = path.split(/[\\/]/);
  return { name: parts.pop()!, folder: parts.join("/") };
};
const folders = (...paths: string[]) => labels(paths.map(file)).map((label) => label.folder);

test("a name on its own needs no folder", () => {
  expect(folders("/a/one.md", "/a/two.md")).toEqual(["", ""]);
});

test("same names get as many folders as they need", () => {
  expect(folders("/x/a/README.md", "/x/b/README.md", "/x/c.md")).toEqual(["a", "b", ""]);
  expect(folders("/one/docs/README.md", "/two/docs/README.md")).toEqual(["one/docs", "two/docs"]);
  expect(folders("C:\\a\\README.md", "C:\\b\\README.md")).toEqual(["a", "b"]);
});

test("a file at the root next to one in a folder", () => {
  expect(folders("/README.md", "/docs/README.md")).toEqual(["", "docs"]);
});

test("the same file in two tabs needs no folder, another of that name does", () => {
  expect(folders("/a/b/one.md", "/a/b/one.md")).toEqual(["", ""]);
  expect(folders("/a/one.md", "/a/one.md", "/b/one.md")).toEqual(["a", "a", "b"]);
});
