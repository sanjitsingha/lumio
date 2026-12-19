import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const api = vi.hoisted(() => ({
  askAi: vi.fn(),
  cancelAi: vi.fn(),
  openAiSource: vi.fn(),
}));
vi.mock("../src/services/tauri", () => ({ api, errorMessage: String }));

const { useQuickAi, historyOf } = await import("../src/hooks/useQuickAi");
const { AiPanel } = await import("../src/components/spotlight/AiPanel");

let host;
let root;
let ai;
// the event listener of each question asked, in order
let listeners;

function Harness({ showQuestions = true }) {
  ai = useQuickAi();
  return ai.chat ? <AiPanel chat={ai.chat} showQuestions={showQuestions} onRetry={ai.retry} /> : null;
}

const say = (n, event) => act(() => listeners[n](event));
const answer = (n, text) => {
  say(n, { type: "text", text });
  say(n, { type: "done" });
};
const questions = () => [...host.querySelectorAll(".self-end")].map((q) => q.textContent);

beforeEach(() => {
  listeners = [];
  for (const fn of Object.values(api)) fn.mockReset().mockResolvedValue(undefined);
  api.askAi.mockImplementation((question, history, onEvent) => {
    listeners.push(onEvent);
    return Promise.resolve();
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root.render(<Harness />));
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("Quick AI conversation", () => {
  it("sends a follow-up with what was asked and answered before", () => {
    act(() => ai.ask("capital of japan"));
    expect(api.askAi).toHaveBeenLastCalledWith("capital of japan", [], expect.any(Function));
    answer(0, "Tokyo.");
    act(() => ai.followUp("and its population?"));
    expect(api.askAi).toHaveBeenLastCalledWith("and its population?", [{ question: "capital of japan", answer: "Tokyo." }], expect.any(Function));
    answer(1, "About 14 million.");
    expect(ai.chat.map((t) => [t.question, t.text, t.status])).toEqual([
      ["capital of japan", "Tokyo.", "done"],
      ["and its population?", "About 14 million.", "done"],
    ]);
    expect(questions()).toEqual(["capital of japan", "and its population?"]);
    expect(host.textContent).toContain("Tokyo.");
    expect(host.textContent).toContain("About 14 million.");
  });

  it("stops an answer still being written when the next question is asked", () => {
    act(() => ai.ask("tell me about tokyo"));
    say(0, { type: "text", text: "Tokyo is" });
    act(() => ai.followUp("in one word?"));
    expect(api.askAi).toHaveBeenLastCalledWith("in one word?", [{ question: "tell me about tokyo", answer: "Tokyo is" }], expect.any(Function));
    // what the first one still sends is dropped
    say(0, { type: "text", text: " big" });
    expect(ai.chat[0]).toMatchObject({ text: "Tokyo is", status: "stopped" });
    expect(host.textContent).toContain("Stopped");
  });

  it("asks a failed follow-up again with the same conversation", () => {
    act(() => ai.ask("capital of japan"));
    answer(0, "Tokyo.");
    act(() => ai.followUp("and france?"));
    say(1, { type: "error", message: "busy" });
    expect(host.textContent).toContain("busy");
    act(() => [...host.querySelectorAll("button")].find((b) => b.textContent === "Try again").click());
    expect(api.askAi).toHaveBeenLastCalledWith("and france?", [{ question: "capital of japan", answer: "Tokyo." }], expect.any(Function));
    expect(ai.chat).toHaveLength(2);
    expect(ai.chat[1].status).toBe("waiting");
  });

  it("starts over and stops what is being written when it closes", () => {
    act(() => ai.ask("capital of japan"));
    act(() => ai.close());
    expect(api.cancelAi).toHaveBeenCalled();
    expect(ai.chat).toBe(null);
    act(() => ai.ask("capital of france"));
    expect(api.askAi).toHaveBeenLastCalledWith("capital of france", [], expect.any(Function));
  });

  it("shows no question while the only one is still in the search field", () => {
    act(() => root.render(<Harness showQuestions={false} />));
    act(() => ai.ask("capital of japan"));
    answer(0, "Tokyo.");
    expect(questions()).toEqual([]);
  });
});

describe("historyOf", () => {
  it("keeps the turns that were answered, even in part", () => {
    expect(
      historyOf([
        { question: "a", text: "1", status: "done" },
        { question: "b", text: "", status: "stopped" },
        { question: "c", text: "half", status: "stopped" },
        { question: "d", text: "cut", status: "error" },
      ]),
    ).toEqual([
      { question: "a", answer: "1" },
      { question: "c", answer: "half" },
    ]);
  });
});
