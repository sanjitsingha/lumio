import { act, createRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const api = vi.hoisted(() => ({
  startFocus: vi.fn(),
  pauseFocus: vi.fn(),
  resumeFocus: vi.fn(),
  endFocus: vi.fn(),
  setFocusSound: vi.fn(),
}));
vi.mock("../src/services/tauri", () => ({ api, errorMessage: (e) => e.message ?? String(e) }));

const { FocusPanel } = await import("../src/components/spotlight/FocusPanel");

const NOW = 1_800_000_000_000;
const MINUTE = 60_000;
const session = (phase, rest) => ({ title: "Write the report", seconds: 1500, phase, ...rest });
const running = () => session({ state: "running", endsAt: NOW + 25 * MINUTE });

let host;
let root;
let panel;
let search;
const on = { close: vi.fn(), type: vi.fn(), error: vi.fn() };

function Page({ state }) {
  const [draft, setDraft] = useState({ title: "", minutes: null });
  return <FocusPanel ref={panel} state={state} draft={draft} onDraft={setDraft} onClose={on.close} onType={on.type} onError={on.error} />;
}

const show = (state) => act(() => root.render(<Page state={{ session: null, seconds: 1500, sound: true, ...state }} />));
const box = () => host.querySelector('section[aria-label="Focus"]');
const title = () => host.querySelector("#focus-title");
const minutes = () => host.querySelector('[aria-label="Minutes"]');
const sound = () => host.querySelector('[role="switch"]');
const radio = (name) => [...host.querySelectorAll('[role="radio"]')].find((r) => r.textContent === name);
const checked = () => host.querySelector('[role="radio"][aria-checked="true"]')?.textContent;
const button = (name) => [...host.querySelectorAll("button")].find((b) => b.textContent === name);
const left = () => host.querySelector('[role="timer"]').textContent;
const click = (el) => act(async () => el.click());
const type = (el, value) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
const key = async (el, name, rest = {}) => {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...rest });
  await act(async () => el.dispatchEvent(event));
  return event;
};
/** Enter in a field, as a browser submits its form: unless the key was prevented. */
const enter = async (el, rest) => {
  const event = await key(el, "Enter", rest);
  if (!event.defaultPrevented) await act(async () => el.form.requestSubmit());
};

beforeEach(() => {
  vi.useFakeTimers({ now: NOW });
  for (const fn of [...Object.values(api), ...Object.values(on)]) fn.mockReset().mockResolvedValue(undefined);
  host = document.createElement("div");
  search = document.createElement("input");
  document.body.append(search, host);
  search.focus();
  root = createRoot(host);
  panel = createRef();
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  search.remove();
  vi.useRealTimers();
});

describe("a new session", () => {
  it("is named, timed and started with the keyboard alone", async () => {
    show();
    expect(document.activeElement).toBe(title());
    expect([checked(), minutes().value, left()]).toEqual(["25 min", "25", "25:00"]);
    type(title(), "Write the report");
    await key(title(), "ArrowUp");
    expect([checked(), minutes().value, left()]).toEqual([undefined, "30", "30:00"]);
    await enter(title());
    expect(api.startFocus.mock.calls).toEqual([["Write the report", 1800, true]]);
    // the next one starts empty
    expect(title().value).toBe("");
  });

  it("takes its time from the offered ones or from what is typed", async () => {
    show({ seconds: 3600 });
    expect([checked(), left()]).toEqual(["1 hour", "1:00:00"]);
    await click(radio("5 min"));
    expect([checked(), minutes().value, left()]).toEqual(["5 min", "5", "5:00"]);
    await key(radio("5 min"), "ArrowRight");
    expect(checked()).toBe("15 min");
    expect(document.activeElement).toBe(radio("15 min"));
    type(minutes(), "90");
    expect([checked(), left()]).toEqual([undefined, "1:30:00"]);
    // what is no time is not taken
    type(minutes(), "");
    expect([minutes().value, left()]).toEqual(["", "1:30:00"]);
    await enter(minutes());
    expect(api.startFocus.mock.calls).toEqual([["", 5400, true]]);
  });

  it("turns the sound alert on and off", async () => {
    show({ sound: false });
    expect(sound().getAttribute("aria-checked")).toBe("false");
    await click(sound());
    expect(api.setFocusSound.mock.calls).toEqual([[true]]);
    await enter(title());
    expect(api.startFocus.mock.calls[0][2]).toBe(false);
  });

  it("is not started by the key that opened Focus, held down", async () => {
    show();
    await enter(title(), { repeat: true });
    expect(api.startFocus).not.toHaveBeenCalled();
    // a held space is still typed
    expect((await key(title(), " ", { repeat: true })).defaultPrevented).toBe(false);
  });

  it("says what went wrong", async () => {
    api.startFocus.mockRejectedValue(new Error("no"));
    show();
    type(title(), "Kept");
    await enter(title());
    expect(on.error.mock.calls).toEqual([["no"]]);
    expect(title().value).toBe("Kept");
  });

  it("leaves the keyboard in its field when a button is pressed", () => {
    show();
    const press = (el) => {
      const event = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
      act(() => el.dispatchEvent(event));
      return event.defaultPrevented;
    };
    expect([press(radio("5 min")), press(sound()), press(minutes())]).toEqual([true, true, false]);
    search.focus();
    press(radio("5 min"));
    expect(document.activeElement).toBe(title());
  });
});

describe("a session", () => {
  it("counts down, second by second", async () => {
    show({ session: running() });
    expect(left()).toBe("25:00");
    expect(box().textContent).toContain("Write the report");
    expect(box().textContent).toContain("25 minutes · Ends at");
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(left()).toBe("24:59");
    await act(() => vi.advanceTimersByTimeAsync(10 * MINUTE));
    expect(left()).toBe("14:59");
    // and stays at nothing until the backend says that it is over
    await act(() => vi.advanceTimersByTimeAsync(60 * MINUTE));
    expect(left()).toBe("0:00");
    expect(vi.getTimerCount()).toBe(0);
  });

  it("pauses and goes on with Space, and with its buttons", async () => {
    show({ session: running() });
    expect(document.activeElement).toBe(box());
    await key(box(), " ");
    expect(api.pauseFocus).toHaveBeenCalledTimes(1);
    await key(box(), " ", { repeat: true });
    expect(api.pauseFocus).toHaveBeenCalledTimes(1);
    show({ session: session({ state: "paused", left: 18 * MINUTE }) });
    expect(left()).toBe("18:00");
    expect(box().textContent).toContain("Paused");
    await act(() => vi.advanceTimersByTimeAsync(MINUTE));
    expect(left()).toBe("18:00");
    await key(box(), " ");
    await click(button("Resume"));
    expect(api.resumeFocus).toHaveBeenCalledTimes(2);
    await click(button("Stop"));
    expect(api.endFocus).toHaveBeenCalledTimes(1);
  });

  it("is started again, or cleared, once its time is up", async () => {
    show({ session: running(), sound: false });
    show({ session: session({ state: "done", at: NOW }), sound: false });
    expect(box().textContent).toContain("Time’s up");
    await click(button("Start again"));
    expect(api.startFocus.mock.calls).toEqual([["Write the report", 1500, false]]);
    await click(button("New"));
    await key(box(), "Enter");
    expect(api.endFocus).toHaveBeenCalledTimes(2);
    await key(box(), "Enter", { repeat: true });
    expect(api.endFocus).toHaveBeenCalledTimes(2);
    // the keyboard is in the title of the next one
    show();
    expect(document.activeElement).toBe(title());
  });

  it("gives the keyboard back to the search field", async () => {
    show({ session: running() });
    await key(box(), "c");
    expect(on.type).toHaveBeenCalledTimes(1);
    await key(box(), "c", { ctrlKey: true });
    await key(box(), " ");
    expect(on.type).toHaveBeenCalledTimes(1);
    expect((await key(box(), "Escape")).defaultPrevented).toBe(true);
    expect(on.close).toHaveBeenCalledTimes(1);
    // a session that ends does not take it from a search
    search.focus();
    show({ session: session({ state: "done", at: NOW }) });
    expect(document.activeElement).toBe(search);
    act(() => panel.current.focus());
    expect(document.activeElement).toBe(box());
  });

  it("has a name of its own without a title", () => {
    show({ session: session({ state: "done", at: NOW }, { title: "" }) });
    expect(box().textContent).toContain("Focus session");
  });
});
