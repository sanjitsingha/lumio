import { useEffect, useState } from "react";
import { api } from "../services/tauri";
import { EVENTS, subscribe } from "../services/events";

/** Super Snippet's snippets, kept up to date; null until known. */
export function useSnippets() {
  const [snippets, setSnippets] = useState(null);
  useEffect(() => {
    api
      .getSnippets()
      .then(setSnippets)
      .catch(() => setSnippets([]));
    return subscribe(EVENTS.snippetsChanged, setSnippets);
  }, []);
  return snippets;
}
