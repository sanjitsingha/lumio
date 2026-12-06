import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const api = vi.hoisted(() => ({
  checkSnippet: vi.fn(),
  previewSnippet: vi.fn(),
  getInstalledApplications: vi.fn(),
  // the page's Shortcuts section
  getPlatformInfo: vi.fn(() => Promise.resolve({ os: "linux" })),
  getShortcutStatus: vi.fn(() => Promise.resolve({ available: true })),
  getCommands: vi.fn(() => Promise.resolve([])),
  endShortcutRecording: vi.fn(() => Promise.resolve({ available: true })),
}));
vi.mock("../src/services/tauri", () => ({ api, errorMessage: String }));
vi.mock("../src/hooks/useSnippets", () => ({ useSnippets: () => [] }));
vi.mock("../src/hooks/useSettings", () => ({ useSettings: () => ({ superSnippet: {} }), useUpdateSettings: () => vi.fn() }));

const { selectionOffsets, serialize } = await import("../src/utils/richText");

// the page keeps what it was doing between visits, so each test loads it anew
const loadPane = async () => {
  vi.resetModules();
  return (await import("../src/components/settings/panes/SuperSnippetPane")).default;
};

let host;
let root;

const button = (name) => [...host.querySelectorAll("button")].find((b) => b.textContent.trim() === name);
const textBox = () => host.querySelector('[role="textbox"]');
/** The Markdown the Text box holds. */
const value = () => serialize(textBox()).text;
const selection = () => selectionOffsets(textBox());
const list = () => document.querySelector('[role="listbox"][aria-label="Placeholders"]');
const options = () => [...(list()?.querySelectorAll('[role="option"]') ?? [])].map((o) => o.textContent);
const chosen = () => list().querySelector('[aria-selected="true"]').textContent;
const frame = () => act(() => new Promise((done) => requestAnimationFrame(done)));

/** Types `text` at the end of the Text box, a character at a time, as the keyboard does. */
async function type(text) {
  for (const ch of text) {
    await act(async () => {
      const box = textBox();
      const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      let node = null;
      while (walker.nextNode()) node = walker.currentNode;
      if (!node) {
        node = document.createTextNode("");
        box.insertBefore(node, box.querySelector("br[data-tail]"));
      }
      node.data += ch;
      const range = document.createRange();
      range.setStart(node, node.data.length);
      document.getSelection().removeAllRanges();
      document.getSelection().addRange(range);
      box.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }
}
/** Selects the Markdown from `start` to `end` of the shown words `words`. */
function selectWords(words) {
  const box = textBox();
  const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const at = walker.currentNode.data.indexOf(words);
    if (at >= 0) {
      const range = document.createRange();
      range.setStart(walker.currentNode, at);
      range.setEnd(walker.currentNode, at + words.length);
      document.getSelection().removeAllRanges();
      document.getSelection().addRange(range);
      document.dispatchEvent(new Event("selectionchange"));
      return;
    }
  }
  throw new Error(`no ${words}`);
}
const press = (key) => act(async () => textBox().dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })));

beforeEach(async () => {
  api.checkSnippet.mockResolvedValue({ errors: [], warnings: [] });
  api.previewSnippet.mockResolvedValue({ rendered: { text: "", fields: [], cursorFromEnd: null } });
  api.getInstalledApplications.mockResolvedValue([]);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  const SuperSnippetPane = await loadPane();
  await act(async () => root.render(<SuperSnippetPane />));
  // the Actions group's row: its name, then its shortcut
  const create = [...host.querySelectorAll("button")].find((b) => b.textContent.trim().startsWith("Create Snippet"));
  await act(async () => create.click());
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("the Text box's placeholders after a {", () => {
  it("are offered when { is typed, narrowed by what follows, and one is put in with Enter", async () => {
    await type("Hi ");
    expect(list()).toBeNull();
    await type("{");
    expect(options()).toHaveLength(10);
    expect(textBox().getAttribute("aria-expanded")).toBe("true");

    await type("da");
    expect(options().map((o) => o.split("{")[0])).toEqual(["Date", "Date and Time", "Day"]);
    expect(chosen()).toContain("Date");
    await press("ArrowDown");
    expect(chosen()).toContain("Date and Time");

    await press("Enter");
    expect(value()).toBe("Hi {datetime}");
    expect(list()).toBeNull();
    await frame();
    expect(selection()[0]).toBe("Hi {datetime}".length);
  });

  it("put an argument in with its name ready to be typed over", async () => {
    await type("{arg");
    await press("Tab");
    expect(value()).toBe('{argument name="name"}');
    await frame();
    expect(selection()).toEqual([16, 20]);
  });

  it("go away with Esc, which does not leave the page, and once the word is closed", async () => {
    await type("{");
    await press("Escape");
    expect(list()).toBeNull();
    expect(textBox()).not.toBeNull();

    await type(" {date");
    expect(options()).toHaveLength(2);
    await type("}");
    expect(list()).toBeNull();
    await type("{zzz");
    expect(list()).toBeNull();
  });

  it("go away when the Text box is left, and are chosen with the mouse", async () => {
    await type("{");
    await act(async () => textBox().dispatchEvent(new FocusEvent("focusout", { bubbles: true })));
    expect(list()).toBeNull();

    await type("{cl");
    await act(async () => list().querySelector('[role="option"]').click());
    expect(value()).toBe("{{clipboard}");
  });
});

describe("the Text box's formatting", () => {
  const formatButton = (name) => host.querySelector(`[role="toolbar"] button[aria-label="${name}"]`);

  it("shows bold as bold, and keeps its Markdown", async () => {
    await type("Hi there");
    selectWords("there");
    await act(async () => formatButton("Bold").click());
    expect(textBox().querySelector("strong").textContent).toBe("there");
    expect(textBox().textContent).toBe("Hi there");
    expect(value()).toBe("Hi **there**");
    // its button shows that the words are bold
    selectWords("there");
    await act(async () => {});
    expect(formatButton("Bold").getAttribute("aria-pressed")).toBe("true");
    expect(formatButton("Italic").getAttribute("aria-pressed")).toBe("false");
    // again: back to plain
    await act(async () => formatButton("Bold").click());
    expect(value()).toBe("Hi there");
    expect(textBox().querySelector("strong")).toBeNull();
  });

  it("never puts the marks around the spaces of the selection", async () => {
    await type("one two");
    selectWords(" two");
    await act(async () => formatButton("Strikethrough").click());
    expect(value()).toBe("one ~~two~~");
    expect(textBox().querySelector("s").textContent).toBe("two");
  });

  it("asks for a link's address beside the selected words, once words are selected", async () => {
    await type("see the site");
    expect(formatButton("Link").disabled).toBe(true);
    selectWords("the site");
    await act(async () => {});
    expect(formatButton("Link").disabled).toBe(false);
    await act(async () => formatButton("Link").click());
    const prompt = document.querySelector('[role="dialog"][aria-label="Link"]');
    const input = prompt.querySelector("input");
    expect(document.activeElement).toBe(input);
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "lummo.space");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })));
    expect(document.querySelector('[role="dialog"][aria-label="Link"]')).toBeNull();
    expect(value()).toBe("see [the site](https://lummo.space)");
    const link = textBox().querySelector("a");
    expect([link.textContent, link.dataset.href]).toEqual(["the site", "https://lummo.space"]);
    // typing goes on after the link, not in it
    expect(selection()).toEqual([value().length, value().length]);
  });
});

describe("the editor's other parts", () => {
  it("keeps the keyword's / before its box", async () => {
    const box = host.querySelector('input[aria-describedby$="-prefix"]');
    expect(box.parentElement.firstElementChild.textContent).toBe("/");
    expect(box.value).toBe("");
  });

  it("has a help button where the gear was, whose card Esc closes without leaving the editor", async () => {
    const help = () => document.querySelector('[role="dialog"][aria-label="Super Snippet Help"]');
    const helpButton = document.querySelector('button[aria-label="Help"]');
    expect(document.querySelector('button[aria-label="Settings"]')).toBeNull();

    await act(async () => helpButton.click());
    expect(help().textContent).toContain("New SnippetCtrl+N");
    expect(help().textContent).toContain("PlaceholdersType {");
    expect(help().textContent).toContain("BoldCtrl+B");

    await act(async () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })));
    expect(help()).toBeNull();
    expect(textBox()).not.toBeNull();
  });
});
