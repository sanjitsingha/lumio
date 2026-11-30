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

/**
 * Quick AI's answer: `null` while closed, else
 * `{ question, text, status: "waiting" | "writing" | "done" | "error", searching, source, error }`.
 */
export function useQuickAi() {
  const [answer, setAnswer] = useState(null);
  // events of an answer that was closed or replaced are dropped
  const current = useRef(0);

  const ask = useCallback((question) => {
    const id = ++current.current;
    const update = (change) => current.current === id && setAnswer((a) => ({ ...a, ...change(a) }));
    let raw = "";
    setAnswer({ question, text: "", status: "waiting", searching: false, source: null, error: null });
    api
      .askAi(question, (event) => {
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

  const close = useCallback(() => {
    current.current++;
    setAnswer((a) => {
      if (a && (a.status === "waiting" || a.status === "writing")) api.cancelAi().catch(() => {});
      return null;
    });
  }, []);

  useEffect(() => close, [close]);
  return { answer, ask, close };
}
