import type { Page } from "@playwright/test";
import type { Document, Events, LinkResult, Settings, Startup } from "../src/api";

export interface Scenario {
  platform?: Startup["platform"];
  settings?: Partial<Settings>;
  documents?: Partial<Document>[];
  active?: number;
  /** Paths `navigate` and `followLink` can lead to. */
  files?: Record<string, Partial<Document>>;
  links?: Record<string, LinkResult | { kind: "document"; path: string; fragment?: string }>;
  /** Removes the CSS Custom Highlight API, as in older webviews. */
  withoutHighlights?: boolean;
}

export type Call = { command: string; args: any };

/** Fills in what a test does not care about. */
export function doc(partial: Partial<Document>): Document {
  const path = partial.path ?? `/home/reader/docs/${partial.name ?? "README.md"}`;
  const cut = path.lastIndexOf("/");
  return {
    tab: 1, path, name: path.slice(cut + 1), folder: path.slice(0, cut), revision: 1,
    html: "", outline: [], title: null, remoteImages: 0, remoteAllowed: false,
    hasMath: false, hasMermaid: false, notices: [], problem: null, gone: false,
    position: null, fragment: null, ...partial,
  };
}

/** Installs a fake Rust side. It runs in the page, before any of the app's own code. */
export async function install(page: Page, scenario: Scenario = {}): Promise<void> {
  const documents = (scenario.documents ?? []).map((partial, i) => doc({ tab: i + 1, ...partial }));
  const files = Object.fromEntries(
    Object.entries(scenario.files ?? {}).map(([path, partial]) => [path, doc({ path, ...partial })]),
  );
  await page.addInitScript(
    ({ scenario, documents, files }) => {
      const callbacks = new Map<number, (message: unknown) => void>();
      const listeners = new Map<string, number[]>();
      let next = 1;
      const byTab = new Map(documents.map((document) => [document.tab, document]));
      for (const document of documents) files[document.path] ??= document;
      const settings = { textSize: 100, recent: [], editor: null, fileManager: null, updates: null, ...scenario.settings };
      const calls: { command: string; args: any }[] = [];

      const emit = (event: string, payload: unknown) => {
        for (const id of listeners.get(event) ?? []) callbacks.get(id)?.({ event, id: 0, payload });
      };
      const show = (tab: number, path: string, fragment: string | null = null) => {
        const document = { ...files[path]!, tab, fragment, revision: (byTab.get(tab)?.revision ?? 0) + 1 };
        byTab.set(tab, document);
        return document;
      };

      const commands: Record<string, (args: any) => unknown> = {
        "plugin:event|listen": ({ event, handler }) => {
          listeners.set(event, [...(listeners.get(event) ?? []), handler]);
          return handler;
        },
        "plugin:event|unlisten": () => null,
        ready: () => ({
          platform: scenario.platform ?? "linux", version: "1.0.0", settings, documents,
          active: scenario.active ?? documents[0]?.tab ?? null,
        }),
        document: ({ tab }) => byTab.get(tab),
        navigate: ({ tab, path }) => show(tab, path),
        follow_link: ({ tab, href, newTab }) => {
          const link = (scenario.links ?? {})[href] as any;
          if (!link) return href.startsWith("#") ? { kind: "fragment", id: `md-${href.slice(1)}` } : { kind: "handled" };
          if (link.kind !== "document" || link.document) return link;
          if (newTab) return { kind: "handled" };
          return { kind: "document", document: show(tab, link.path, link.fragment ?? null) };
        },
        reload: ({ tab, force }) => {
          const current = byTab.get(tab)!;
          const healed = (window as any).mock.onReload?.(current, force) ?? current;
          const document = { ...healed, tab, fragment: null, revision: current.revision + 1 };
          byTab.set(tab, document);
          return document;
        },
        load_remote_images: ({ tab }) => {
          const current = byTab.get(tab)!;
          const html = current.html.replace(/<span class="md-remote-image"[^>]*>([^<]*)<\/span>/g, '<img alt="$1">')
            .replaceAll(" md-mermaid-blocked", "");
          const document = { ...current, html, remoteAllowed: true, revision: current.revision + 1 };
          byTab.set(tab, document);
          return document;
        },
        install_update: () => ({ kind: "installed" }),
        open_in_editor: () => ({ kind: "opened" }),
        choose_editor: () => ({ kind: "cancelled" }),
        close_tab: ({ tab }) => void byTab.delete(tab),
      };

      Object.assign(window, {
        __TAURI_INTERNALS__: {
          transformCallback(callback: (message: unknown) => void) {
            callbacks.set(next, callback);
            return next++;
          },
          unregisterCallback: (id: number) => callbacks.delete(id),
          // A real round trip is never synchronous.
          invoke: async (command: string, args: any = {}) => {
            if (!command.startsWith("plugin:")) calls.push({ command, args });
            await new Promise((resolve) => setTimeout(resolve, 1));
            const result = commands[command]?.(args) ?? null;
            return result === null ? null : structuredClone(result);
          },
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
        mock: {
          calls, emit,
          /** A document as Rust would have it after the file changed. */
          change(tab: number, changes: object) {
            const current = byTab.get(tab)!;
            byTab.set(tab, { ...current, ...changes, revision: current.revision + 1 });
            emit("document_updated", { tab });
          },
          open(document: any, activate: boolean) {
            byTab.set(document.tab, document);
            emit("document_opened", { tab: document.tab, activate });
          },
        },
      });
      if (scenario.withoutHighlights) delete (window as any).Highlight;
    },
    { scenario, documents, files },
  );
}

export const emit = <K extends keyof Events>(page: Page, event: K, payload: Events[K]) =>
  page.evaluate(([event, payload]) => (window as any).mock.emit(event, payload), [event, payload] as const);
export const change = (page: Page, tab: number, changes: Partial<Document>) =>
  page.evaluate(([tab, changes]) => (window as any).mock.change(tab, changes), [tab, changes] as const);
export const openDocument = (page: Page, document: Document, activate = true) =>
  page.evaluate(([document, activate]) => (window as any).mock.open(document, activate), [document, activate] as const);
export const calls = async (page: Page, command?: string): Promise<Call[]> => {
  const all: Call[] = await page.evaluate(() => (window as any).mock.calls);
  return command ? all.filter((call) => call.command === command) : all;
};
