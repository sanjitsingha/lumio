import { useState } from "react";
import { Editor, Library } from "../settings/panes/SuperSnippetPane";
import DownloadAnyPane from "../settings/panes/DownloadAnyPane";
import AutoQuitPane from "../settings/panes/AutoQuitPane";
import { useSnippets } from "../../hooks/useSnippets";
import { api } from "../../services/tauri";
import { formOf } from "../../utils/snippets";

/** Create Snippet or All Snippets, with the editor in place of the list for a new or an edited snippet. */
function Snippets({ start, onClose, onError }) {
  const snippets = useSnippets();
  const [editing, setEditing] = useState(start === "new" ? { original: null, form: formOf(null) } : null);
  if (editing) {
    return (
      <Editor
        editing={editing}
        onChange={setEditing}
        compact
        onError={onError}
        onDone={(saved) => {
          // a snippet made from the search: Spotlight's work is done
          if (start === "new") {
            if (saved) api.hideSpotlight();
            else onClose();
            return;
          }
          setEditing(null);
        }}
      />
    );
  }
  if (!snippets) return null;
  return (
    <Library
      snippets={snippets}
      listing
      inside
      onListing={(open) => !open && onClose()}
      onNew={() => setEditing({ original: null, form: formOf(null) })}
      onEdit={(snippet) => setEditing({ original: snippet, form: formOf(snippet) })}
    />
  );
}

/**
 * A page of one of Lummo's apps, opened inside Spotlight by its result (`id`):
 * Create Snippet, All Snippets, New Download, Download History, Apps to Quit.
 * Its way back, and Esc where the page does not use it, is `onClose`, to the search.
 */
export function InsidePanel({ id, onClose, onError }) {
  const page = {
    "lummo:supersnippet/new": <Snippets start="new" onClose={onClose} onError={onError} />,
    "lummo:supersnippet/all": <Snippets start="all" onClose={onClose} onError={onError} />,
    "lummo:downloadany/new": <DownloadAnyPane inside="new" onClose={onClose} />,
    "lummo:downloadany/history": <DownloadAnyPane inside="list" onClose={onClose} />,
    "lummo:autoquit/apps": <AutoQuitPane inside onClose={onClose} />,
  }[id];
  if (!page) return null;
  return (
    <div
      onKeyDown={(e) => {
        if (e.key === "Escape" && !e.defaultPrevented) {
          e.preventDefault();
          onClose();
        }
      }}
      // tall enough for its dropdowns, which stay inside Spotlight; a longer page scrolls
      className="scroll-hidden min-h-[300px] max-h-[480px]"
    >
      {page}
    </div>
  );
}
