import { PANES, PaneIcon } from "../Sidebar";

const pane = PANES.find((p) => p.id === "autoquit");

/** Auto Quit: for now only its icon and name, in the middle of the pane. */
export default function AutoQuitPane() {
  return (
    // the full height of the window, less the settings page's own padding (pt-7 + pb-10)
    <div className="flex min-h-[calc(100vh-68px)] flex-col items-center justify-center text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
    </div>
  );
}
