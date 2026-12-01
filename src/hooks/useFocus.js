import { useEffect, useState } from "react";
import { api } from "../services/tauri";
import { EVENTS, subscribe } from "../services/events";

/** The state of Focus, the timer inside Spotlight; null until it is known. */
export function useFocus() {
  const [state, setState] = useState(null);
  useEffect(() => {
    const load = () => api.getFocus().then(setState).catch(() => {});
    load();
    const offChanged = subscribe(EVENTS.focusChanged, setState);
    // in case one was missed while the page slept
    const offShown = subscribe(EVENTS.spotlightShown, load);
    return () => {
      offChanged();
      offShown();
    };
  }, []);
  return state;
}
