import { showAbout } from "./about";
import { api, type EditorResult, type MenuCommand } from "./api";
import { accept } from "./document";
import { openFind } from "./find";
import { canStep, step } from "./history";
import { hasOutline, toggleOutline } from "./outline";
import { print } from "./print";
import { state } from "./state";
import { closeTab, stepTab } from "./tabs";
import { largerText, resetText, smallerText } from "./textsize";
import { announce, attempt, showToast } from "./toast";

export type Command = MenuCommand;

const hasText = () => !!state.active?.article;

/** When a command is missing here it is always available. */
const available: Partial<Record<Command, () => boolean>> = {
  find: hasText,
  print: hasText,
  outline: () => hasOutline(),
  reload: () => !!state.active,
  open_in_editor: () => !!state.active && state.active.doc?.problem?.kind !== "missing",
  back: () => canStep(-1),
  forward: () => canStep(1),
  clear_recent: () => state.settings.recent.length > 0,
};

export const isAvailable = (command: Command) => available[command]?.() ?? true;

async function reload(): Promise<void> {
  const tab = state.active;
  if (!tab) return;
  const doc = await attempt(api.reload(tab.id));
  if (doc) accept(doc);
}

async function editor(work: Promise<EditorResult>): Promise<void> {
  const result = await attempt(work);
  if (result?.kind === "failed") showToast(result.message);
}

const actions: Record<Command, () => void> = {
  open: () => void attempt(api.openDialog()),
  close_tab: () => void closeTab(state.active),
  find: openFind,
  print: () => void print(),
  outline: () => toggleOutline(),
  reload: () => void reload(),
  open_in_editor: () => void editor(api.openInEditor(state.active!.id)),
  change_editor: () => void editor(api.chooseEditor()),
  text_larger: largerText,
  text_smaller: smallerText,
  text_reset: resetText,
  back: () => void step(-1),
  forward: () => void step(1),
  next_tab: () => stepTab(1),
  previous_tab: () => stepTab(-1),
  clear_recent: () => void attempt(api.clearRecent().then(() => announce("Recent files cleared"))),
  about: showAbout,
};

export function run(command: Command): void {
  if (isAvailable(command)) actions[command]();
}

let last: { command: Command; time: number; menu: boolean } | null = null;

/**
 * On macOS one key press can arrive twice: as a key event here and through the menu bar.
 * The second one from the other side within a moment is dropped.
 */
export function runFrom(source: "menu" | "keyboard", command: Command): void {
  const now = performance.now();
  const menu = source === "menu";
  if (last && last.command === command && last.menu !== menu && now - last.time < 120) return;
  last = { command, time: now, menu };
  run(command);
}
