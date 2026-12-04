import { useEffect, useState } from "react";
import { api } from "../services/tauri";
import { EVENTS, subscribe } from "../services/events";

/** Download Any's tools and downloads, kept up to date; null until known. */
export function useDownloadAny() {
  const [state, setState] = useState(null);
  useEffect(() => {
    api.getDownloadAny().then(setState).catch(() => {});
    return subscribe(EVENTS.downloadAnyChanged, setState);
  }, []);
  return [state, setState];
}
