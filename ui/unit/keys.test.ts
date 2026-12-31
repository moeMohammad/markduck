import { expect, test } from "vitest";
import { keyAction, shortcutText, type KeyPress, type Platform } from "../src/keys";

function press(combination: string, extra: Partial<KeyPress> = {}): KeyPress {
  const parts = combination.split("+").map((part) => part || "+");
  const key = parts.pop()!;
  return {
    key,
    code: /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : /^\d$/.test(key) ? `Digit${key}` : "",
    ctrlKey: parts.includes("Ctrl"), metaKey: parts.includes("Cmd"),
    altKey: parts.includes("Alt"), shiftKey: parts.includes("Shift"), ...extra,
  };
}
const act = (event: KeyPress, platform: Platform = "linux", typing = false) => {
  const action = keyAction(event, platform, typing);
  return action?.kind === "command" ? action.command : action;
};

test("shortcuts with Ctrl, and with Cmd on macOS", () => {
  const expected = {
    o: "open", w: "close_tab", f: "find", p: "print", e: "open_in_editor", r: "reload",
    "=": "text_larger", "-": "text_smaller", "0": "text_reset",
  };
  for (const [key, command] of Object.entries(expected)) {
    expect(act(press(`Ctrl+${key}`))).toBe(command);
    expect(act(press(`Cmd+${key}`), "macos")).toBe(command);
    expect(act(press(`Ctrl+${key}`), "macos")).toBeNull();
  }
  expect(act(press("Ctrl+Shift+O"))).toBe("outline");
  expect(act(press("Cmd+Shift+O"), "macos")).toBe("outline");
  expect(act(press("Ctrl+3"))).toEqual({ kind: "tab", number: 3 });
});

test("tabs switch with Ctrl everywhere", () => {
  for (const platform of ["linux", "windows", "macos"] as const) {
    expect(act(press("Ctrl+Tab"), platform)).toBe("next_tab");
    expect(act(press("Ctrl+Shift+Tab"), platform)).toBe("previous_tab");
  }
  // WebKitGTK on X11.
  expect(act(press("Ctrl+Shift+Tab", { key: "Unidentified", code: "Tab" }))).toBe("previous_tab");
});

test("back and forward", () => {
  expect(act(press("Alt+ArrowLeft"))).toBe("back");
  expect(act(press("Alt+ArrowRight"))).toBe("forward");
  expect(act(press("Cmd+["), "macos")).toBe("back");
  expect(act(press("Cmd+]"), "macos")).toBe("forward");
  expect(act(press("Alt+ArrowLeft"), "macos")).toBeNull();
});

test("vim keys, except while typing", () => {
  expect(act(press("j"))).toEqual({ kind: "scroll", unit: "line", delta: 1 });
  expect(act(press("u"))).toEqual({ kind: "scroll", unit: "half", delta: -1 });
  expect(act(press("Shift+G"))).toEqual({ kind: "scroll", unit: "end", delta: 1 });
  expect(act(press("g"))).toEqual({ kind: "g" });
  expect(act(press("/"))).toBe("find");
  expect(act(press("Shift+N"))).toEqual({ kind: "match", delta: -1 });
  for (const key of ["j", "k", "d", "u", "g", "n", "/", " ", "Home"]) expect(act(press(key), "linux", true)).toBeNull();
  expect(act(press("Ctrl+f"), "linux", true)).toBe("find");
});

test("other keyboard layouts", () => {
  // Arabic: the key labelled J types a different letter.
  expect(act(press("j", { key: "ت", code: "KeyJ" }))).toEqual({ kind: "scroll", unit: "line", delta: 1 });
  expect(act(press("Ctrl+f", { key: "ب", code: "KeyF" }))).toBe("find");
  // Dvorak: the letter counts, not the place of the key.
  expect(act(press("Ctrl+f", { key: "f", code: "KeyY" }))).toBe("find");
  // AZERTY: digits need Shift, but Ctrl with the key alone still picks a tab.
  expect(act(press("Ctrl+&", { code: "Digit1" }))).toEqual({ kind: "tab", number: 1 });
  // US: plus is Shift with equals. German: plus has its own key. Keypads have both.
  expect(act(press("Ctrl+Shift++", { key: "+" }))).toBe("text_larger");
  expect(act(press("Ctrl++", { code: "BracketRight" }))).toBe("text_larger");
  expect(act(press("Ctrl+-", { code: "NumpadSubtract" }))).toBe("text_smaller");
  // German: the slash is Shift with 7. AltGr types characters and triggers nothing.
  expect(act(press("Shift+/", { code: "Digit7" }))).toBe("find");
  expect(act(press("Ctrl+Alt+e", { key: "€", code: "KeyE" }), "windows")).toBeNull();
});

test("browser shortcuts are blocked, copy and select all are not", () => {
  expect(act(press("Ctrl+s"))).toEqual({ kind: "block" });
  expect(act(press("Ctrl+u"))).toEqual({ kind: "block" });
  expect(act(press("F5"))).toBe("reload");
  expect(act(press("Ctrl+c"))).toBeNull();
  expect(act(press("Ctrl+a"))).toBeNull();
  expect(act(press("Cmd+h"), "macos")).toBeNull();
  expect(act(press("Cmd+q"), "macos")).toBeNull();
});

test("shortcuts are written the way each system writes them", () => {
  expect(shortcutText("open", "linux")).toBe("Ctrl+O");
  expect(shortcutText("outline", "windows")).toBe("Ctrl+Shift+O");
  expect(shortcutText("outline", "macos")).toBe("⇧⌘O");
  expect(shortcutText("about", "linux")).toBe("");
});
