import { act, createRef } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const api = vi.hoisted(() => ({
  getClips: vi.fn(),
  getScreenshots: vi.fn(),
  copyClip: vi.fn(),
  copyScreenshot: vi.fn(),
  hideSpotlight: vi.fn(),
}));
vi.mock("../src/services/tauri", () => ({ api, errorMessage: String }));

const { QuickPanel } = await import("../src/components/spotlight/QuickPanel");

const NOW = 1_800_000_000_000;
const clip = (id, rest) => ({ id, at: NOW - id * 60_000, count: 1, names: [], length: 0, text: null, name: null, ...rest });

let host;
let root;
let panel;
const onError = vi.fn();

const rows = () => [...host.querySelectorAll('[role="option"]')];
const row = (text) => rows().find((r) => r.textContent.includes(text));
const chosen = () => rows().find((r) => r.getAttribute("aria-selected") === "true");
const tip = () => document.querySelector('[role="tooltip"]');
const tipShows = () => tip().className.includes("opacity-100");
const preview = () => host.querySelector(".border-l");
const wait = (ms) => act(() => vi.advanceTimersByTimeAsync(ms));
const point = (el, x, y) => act(() => el.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, clientX: x, clientY: y })));
const click = (el) => act(async () => el.dispatchEvent(new MouseEvent("click", { bubbles: true })));

beforeEach(async () => {
  vi.useFakeTimers({ now: NOW });
  for (const fn of Object.values(api)) fn.mockReset().mockResolvedValue(undefined);
  onError.mockReset();
  api.getClips.mockResolvedValue([
    clip(1, { kind: "text", text: "Newest text", length: 11 }),
    clip(2, { kind: "link", text: "https://lummo.space/docs" }),
    clip(3, { kind: "image" }),
    clip(4, { kind: "file", name: "a.pdf", count: 2, names: ["a.pdf", "b.txt"] }),
  ]);
  api.getScreenshots.mockResolvedValue([{ name: "Screenshot from today.png", key: "ab", modified: NOW - 9 * 60_000 }]);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  panel = createRef();
  act(() => root.render(<QuickPanel ref={panel} onError={onError} />));
  await wait(50);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.useRealTimers();
});

describe("QuickPanel", () => {
  it("lists everything, newest first, and previews the first", () => {
    expect(rows().map((r) => r.textContent)).toEqual(["Newest text1m", "lummo.space/docs2m", "Copied image3m", "a.pdf and 1 more4m", "Screenshot from today.png9m"]);
    expect(chosen()).toBe(rows()[0]);
    expect(preview().textContent).toContain("Newest text");
  });

  it("previews the row under the pointer", () => {
    point(row("a.pdf"), 50, 140);
    expect(chosen()).toBe(row("a.pdf"));
    expect(preview().textContent).toContain("b.txt");
  });

  it("names a picture below it", () => {
    point(row("Screenshot"), 50, 180);
    expect(preview().querySelector("img")).toBeTruthy();
    expect(preview().textContent).toMatch(/^Screenshot from today\.pngImage · /);
    point(row("Copied image"), 50, 100);
    expect(preview().textContent).toMatch(/^Copied imageImage · /);
    // a picture that cannot be shown has its name once
    act(() => preview().querySelector("img").dispatchEvent(new Event("error")));
    expect(preview().textContent.match(/Copied image/g)).toHaveLength(1);
  });

  it("has no button of its own to copy with", () => {
    expect([...host.querySelectorAll("button")].map((b) => b.textContent)).toEqual(["All types"]);
  });

  it("copies the row that is clicked and then closes", async () => {
    await click(row("lummo.space"));
    expect(api.copyClip).toHaveBeenCalledExactlyOnceWith(2);
    expect(chosen()).toBe(rows()[1]);
    expect(rows()[1].textContent).toBe("lummo.space/docsCopied");
    // a double click is one copy
    await click(row("lummo.space"));
    expect(api.copyClip).toHaveBeenCalledTimes(1);
    expect(api.hideSpotlight).not.toHaveBeenCalled();
    await wait(500);
    expect(api.hideSpotlight).toHaveBeenCalledTimes(1);
  });

  it("copies the chosen row with Enter", async () => {
    act(() => panel.current.move(1));
    act(() => panel.current.move(1));
    await act(async () => panel.current.copy());
    expect(api.copyClip).toHaveBeenCalledExactlyOnceWith(3);
    expect(rows()[2].textContent).toBe("Copied imageCopied");
  });

  it("says when a copy fails, and can be tried again", async () => {
    api.copyClip.mockRejectedValueOnce("gone");
    await click(row("Newest"));
    expect(onError).toHaveBeenCalledWith("gone");
    expect(row("Newest").textContent).toBe("Newest text1m");
    await click(row("Newest"));
    expect(api.copyClip).toHaveBeenCalledTimes(2);
  });

  it("shows its tip once the pointer has been over the list a moment", async () => {
    expect(tip().textContent).toBe("Click to copy");
    expect(tipShows()).toBe(false);
    point(rows()[0], 50, 20);
    await wait(300);
    expect(tipShows()).toBe(false);
    point(rows()[1], 50, 60);
    await wait(150);
    expect(tipShows()).toBe(true);
    act(() => panel.current.move(1));
    expect(tipShows()).toBe(false);
  });

  it("hides its tip when the pointer leaves, the window loses the focus, or something is copied", async () => {
    const list = host.querySelector('[role="listbox"]');
    const hide = [
      () => act(() => list.dispatchEvent(new MouseEvent("mouseout", { bubbles: true, relatedTarget: document.body }))),
      () => act(() => window.dispatchEvent(new Event("blur"))),
      () => click(rows()[0]),
    ];
    let y = 10;
    for (const how of hide) {
      point(rows()[0], 50, (y += 5));
      await wait(450);
      expect(tipShows()).toBe(true);
      await how();
      expect(tipShows()).toBe(false);
    }
  });

  it("does not choose the rows the pointer crosses on its way to the preview", async () => {
    point(rows()[1], 50, 60);
    expect(chosen()).toBe(rows()[1]);
    // to the right, and over the next row
    point(rows()[2], 90, 80);
    point(rows()[2], 140, 90);
    expect(chosen()).toBe(rows()[1]);
    act(() => host.querySelector('[role="listbox"]').dispatchEvent(new MouseEvent("mouseout", { bubbles: true, relatedTarget: document.body })));
    await wait(300);
    expect(chosen()).toBe(rows()[1]);
    // but one it stays on
    point(rows()[2], 50, 80);
    point(rows()[3], 90, 100);
    await wait(150);
    expect(chosen()).toBe(rows()[3]);
  });

  it("keeps the keyboard's choice while rows scroll under a resting pointer", () => {
    point(rows()[0], 50, 20);
    act(() => panel.current.move(1));
    // what WebKit sends after the list scrolled: the same place, another row
    point(rows()[3], 50, 20);
    expect(chosen()).toBe(rows()[1]);
    point(rows()[3], 50, 24);
    expect(chosen()).toBe(rows()[3]);
  });
});
