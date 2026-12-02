import { useState } from "react";
import { PANES, PaneIcon } from "../Sidebar";
import { FocusTimer } from "../../focus/FocusTimer";
import { useFocus } from "../../../hooks/useFocus";
import { toast } from "../../../stores/toastStore";

const pane = PANES.find((p) => p.id === "focus");
const NO_DRAFT = { title: "", minutes: null };
/** What was typed for the next session, kept while other pages are shown. */
let kept = NO_DRAFT;

/** Focus: a timer with a title and a sound alert, which goes on while this page is closed. */
export default function FocusPane() {
  const state = useFocus();
  const [draft, setDraft] = useState(kept);
  const onDraft = (next) => {
    kept = next;
    setDraft(next);
  };
  return (
    <div>
      <div className="flex flex-col items-center pt-8 pb-8 text-center">
        <PaneIcon icon={pane.icon} size={96} />
        <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
      </div>
      {state && <FocusTimer state={state} draft={draft} onDraft={onDraft} onError={(message) => toast.error(message)} />}
      <p className="mt-2 px-1 text-[11.5px] leading-[16px] font-light text-secondary">
        The timer goes on when this window is closed. When the time is up, a notification says so, with a chime unless the sound alert is off. You can also find Focus by searching for it in Spotlight.
      </p>
    </div>
  );
}
