import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const api = vi.hoisted(() => ({
  checkSnippet: vi.fn(),
  previewSnippet: vi.fn(),
  getInstalledApplications: vi.fn(),
}));
vi.mock("../src/services/tauri", () => ({ api, errorMessage: String }));
vi.mock("../src/hooks/useSnippets", () => ({ useSnippets: () => [] }));
vi.mock("../src/hooks/useSettings", () => ({ useSettings: () => ({ superSnippet: {} }), useUpdateSettings: () => vi.fn() }));

// the page keeps what it was doing between visits, so each test loads it anew
const loadPane = async () => {
  vi.resetModules();
  return (await import("../src/components/settings/panes/SuperSnippetPane")).default;
};

let host;
let root;

const button = (name) => [...host.querySelectorAll("button")].find((b) => b.textContent.trim() === name);
const textBox = () => host.querySelector("textarea");
const list = () => document.querySelector('[role="listbox"][aria-label="Placeholders"]');
const options = () => [...(list()?.querySelectorAll('[role="option"]') ?? [])].map((o) => o.textContent);
const chosen = () => list().querySelector('[aria-selected="true"]').textContent;
const frame = () => act(() => new Promise((done) => requestAnimationFrame(done)));

/** Types `text` at the end of the Text box, a character at a time, as the keyboard does. */
async function type(text) {
  const area = textBox();
  const setValue = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set;
  for (const ch of text) {
    await act(async () => {
      setValue.call(area, area.value + ch);
      area.setSelectionRange(area.value.length, area.value.length);
      area.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }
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
    expect(textBox().value).toBe("Hi {datetime}");
    expect(list()).toBeNull();
    await frame();
    expect(textBox().selectionStart).toBe("Hi {datetime}".length);
  });

  it("put an argument in with its name ready to be typed over", async () => {
    await type("{arg");
    await press("Tab");
    expect(textBox().value).toBe('{argument name="name"}');
    await frame();
    expect([textBox().selectionStart, textBox().selectionEnd]).toEqual([16, 20]);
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
    expect(textBox().value).toBe("{{clipboard}");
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
