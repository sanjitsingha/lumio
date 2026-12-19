import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../services/tauri";

/** What some models write besides the answer: their thoughts before it, and marks for the pages they read. */
export const onlyAnswer = (text) =>
  text
    .replace(/^\s*<think>[\s\S]*?(<\/think>|$)/, "")
    .replace(/\s*【[^】]*$/, "")
    .replace(/\s*(【[^】]*】)+(?=[.,;:!?\s]|$)/g, "")
    .replace(/【[^】]*】/g, "")
    .trimStart();

export const isWriting = (turn) => turn?.status === "waiting" || turn?.status === "writing";

/** The turns that go with the next question: those that were answered, even in part. */
export const historyOf = (turns) =>
  turns.filter((t) => t.status !== "error" && t.text).map((t) => ({ question: t.question, answer: t.text }));

/** A turn still being answered when the next question is asked keeps what it had. */
const stopped = (turn) => (isWriting(turn) ? { ...turn, status: "stopped", searching: false } : turn);

/**
 * Quick AI's conversation: `null` while closed, else its turns, oldest first,
 * each `{ question, text, status: "waiting" | "writing" | "done" | "stopped" | "error", searching, source, error }`.
 * Only the last one is ever being answered.
 */
export function useQuickAi() {
  const [chat, setChat] = useState(null);
  // the conversation as last shown, for the next question
  const shown = useRef(null);
  useEffect(() => {
    shown.current = chat;
  });
  // events of an answer that was closed or replaced are dropped
  const current = useRef(0);

  const run = useCallback((question, before) => {
    const id = ++current.current;
    const update = (change) =>
      current.current === id && setChat((all) => all && [...all.slice(0, -1), { ...all.at(-1), ...change(all.at(-1)) }]);
    let raw = "";
    setChat([...before, { question, text: "", status: "waiting", searching: false, source: null, error: null }]);
    api
      .askAi(question, historyOf(before), (event) => {
        if (event.type === "searching") update(() => ({ searching: true }));
        else if (event.type === "source") update(() => ({ source: event.source }));
        else if (event.type === "text") {
          raw += event.text;
          update(() => ({ text: onlyAnswer(raw), status: onlyAnswer(raw) ? "writing" : "waiting" }));
        } else if (event.type === "done") {
          update((a) =>
            a.text ? { status: "done" } : { status: "error", error: "The answer was empty. Try again." },
          );
        } else {
          update(() => ({ status: "error", error: event.message }));
        }
      })
      .catch((e) => update(() => ({ status: "error", error: errorMessage(e) })));
  }, []);

  /** Starts a conversation. */
  const ask = useCallback((question) => run(question, []), [run]);

  /** Asks the next question of the conversation; one still being answered stops there. */
  const followUp = useCallback((question) => run(question, (shown.current ?? []).map(stopped)), [run]);

  /** Asks the last question again. */
  const retry = useCallback(() => {
    const turns = shown.current;
    if (turns?.length) run(turns.at(-1).question, turns.slice(0, -1));
  }, [run]);

  const close = useCallback(() => {
    current.current++;
    setChat((turns) => {
      if (isWriting(turns?.at(-1))) api.cancelAi().catch(() => {});
      return null;
    });
  }, []);

  useEffect(() => close, [close]);
  return { chat, ask, followUp, retry, close };
}
