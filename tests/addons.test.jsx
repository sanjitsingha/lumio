import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import AddonsPane from "../src/components/settings/panes/AddonsPane";

// this copy of Lummo, as `get_platform_info` describes it
const platform = vi.hoisted(() => ({ current: null }));
vi.mock("../src/hooks/usePlatform", () => ({ usePlatform: () => platform.current }));
// no backend here: settings as they start (null), Download Any's tools not yet known
const saved = vi.hoisted(() => ({ settings: null, update: null }));
vi.mock("../src/hooks/useSettings", () => ({ useSettings: () => saved.settings, useUpdateSettings: () => saved.update ?? vi.fn() }));
vi.mock("../src/hooks/useDownloadAny", () => ({ useDownloadAny: () => [null, vi.fn()] }));
const backend = vi.hoisted(() => ({ setShortcut: null }));
vi.mock("../src/services/tauri", () => ({
  api: { setShortcut: (...args) => backend.setShortcut?.(...args), setUpDownloadAny: () => Promise.resolve() },
  errorMessage: String,
}));

afterEach(() => {
  cleanup();
  platform.current = null;
  saved.settings = null;
  saved.update = null;
  backend.setShortcut = null;
  vi.useRealTimers();
});

const names = () => [...document.querySelectorAll("section .text-label")].map((n) => n.textContent);
const search = (text) => fireEvent.change(screen.getByLabelText("Search addons"), { target: { value: text } });

describe("Addons", () => {
  it("lists every app of the sidebar's Applications, in its order", () => {
    render(<AddonsPane onOpen={() => {}} />);
    expect(screen.getByRole("heading", { name: "Recently Added" })).toBeTruthy();
    expect(names()).toEqual(["Auto Quit", "Download Any", "Super Snippet", "Key Click"]);
    expect(screen.getAllByText("Free")).toHaveLength(4);
  });

  it("finds an app by its name or by what it is", () => {
    render(<AddonsPane onOpen={() => {}} />);
    search("text");
    expect(names()).toEqual(["Super Snippet"]);
    search("youtube down");
    expect(names()).toEqual(["Download Any"]);
    search("keyboard");
    expect(names()).toEqual(["Key Click"]);
    search("nothing like it");
    expect(names()).toEqual([]);
    expect(screen.getByText("No addon has that name")).toBeTruthy();
  });

  it("clears the search with Escape and the clear button", () => {
    render(<AddonsPane onOpen={() => {}} />);
    search("quit");
    fireEvent.keyDown(screen.getByLabelText("Search addons"), { key: "Escape" });
    expect(names()).toHaveLength(4);
    search("quit");
    fireEvent.click(screen.getByLabelText("Clear search"));
    expect(names()).toHaveLength(4);
  });

  it("sorts by the order chosen from the sort menu, and keeps it", () => {
    const sortBy = (name) => {
      fireEvent.click(screen.getByRole("button", { name: "Sort" }));
      fireEvent.click(screen.getByRole("menuitem", { name: name }));
    };
    const { unmount } = render(<AddonsPane onOpen={() => {}} />);
    sortBy("A–Z");
    expect(screen.getByRole("heading", { name: "A–Z" })).toBeTruthy();
    expect(names()).toEqual(["Auto Quit", "Download Any", "Key Click", "Super Snippet"]);
    // still so when the page is shown again
    unmount();
    render(<AddonsPane onOpen={() => {}} />);
    expect(names()).toEqual(["Auto Quit", "Download Any", "Key Click", "Super Snippet"]);
    sortBy("Recently Added");
    expect(names()).toEqual(["Auto Quit", "Download Any", "Super Snippet", "Key Click"]);
  });

  it("opens an app's page, where it is installed, and goes back", () => {
    const onOpen = vi.fn();
    const { unmount } = render(<AddonsPane onOpen={onOpen} />);
    search("snippet");
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    // its page, not yet the app's own
    expect(onOpen).not.toHaveBeenCalled();
    expect(screen.getByRole("heading", { level: 1, name: "Super Snippet" })).toBeTruthy();
    expect(screen.getByText("Text Expander")).toBeTruthy();
    expect(screen.getByText(/keeps text you use often/)).toBeTruthy();
    expect(screen.getByText("Placeholders")).toBeTruthy();

    // built into Lummo: installed already, so there is nothing to install
    expect(screen.getByText("Installed")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(onOpen).toHaveBeenCalledWith("supersnippet");

    // the page and its app stay so when shown again
    unmount();
    render(<AddonsPane onOpen={onOpen} />);
    expect(screen.getByText("Installed")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back to Addons" }));
    expect(names()).toHaveLength(4);
  });

  it("installs Key Click, which does not come installed, with its hotkey", async () => {
    vi.useFakeTimers();
    // as the backend starts it: waiting in Addons
    saved.settings = { addons: { removed: ["keyclick"] }, shortcuts: { bindings: {} } };
    saved.update = vi.fn(() => Promise.resolve({}));
    backend.setShortcut = vi.fn(() => Promise.resolve({}));
    render(<AddonsPane onOpen={() => {}} />);
    search("click");
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(screen.getByRole("heading", { level: 1, name: "Key Click" })).toBeTruthy();
    expect(screen.queryByText("Installed")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    await vi.advanceTimersByTimeAsync(1200);
    expect(saved.update).toHaveBeenCalledWith({ addons: { removed: [] } });
    expect(backend.setShortcut).toHaveBeenCalledWith("lummo:keyclick/labels", "Ctrl+Alt+Space");
    fireEvent.click(screen.getByRole("button", { name: "Back to Addons" }));
  });

  it("gives no hotkey to Key Click when it has one already", async () => {
    vi.useFakeTimers();
    saved.settings = { addons: { removed: ["keyclick"] }, shortcuts: { bindings: { "lummo:keyclick/labels": "Alt+;" } } };
    saved.update = vi.fn(() => Promise.resolve({}));
    backend.setShortcut = vi.fn(() => Promise.resolve({}));
    render(<AddonsPane onOpen={() => {}} />);
    search("click");
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    await vi.advanceTimersByTimeAsync(1200);
    expect(saved.update).toHaveBeenCalled();
    expect(backend.setShortcut).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Back to Addons" }));
  });

  it("leaves out the apps this copy of Lummo does not have, as the Store's Download Any", () => {
    platform.current = { unavailableApps: ["downloadany"] };
    render(<AddonsPane onOpen={() => {}} />);
    expect(names()).toEqual(["Auto Quit", "Super Snippet", "Key Click"]);
    search("youtube");
    expect(names()).toEqual([]);
  });
});
