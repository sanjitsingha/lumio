import { cx } from "../../utils/cx";

export const PANES = [
  { id: "general", label: "General", icon: "/settings-icons/general.svg" },
  { id: "spotlight", label: "Spotlight", icon: "/settings-icons/spotlight.svg" },
  { id: "capslock", label: "Caps Indicator", icon: "/settings-icons/capslock.svg" },
  { id: "shortcuts", label: "Shortcut", icon: "/settings-icons/shortcuts.svg" },
  { id: "ai", label: "AI", icon: "/settings-icons/ai.svg" },
  // keeps its red in the sidebar, where the other icons are shown in gray
  { id: "autoquit", label: "Auto Quit", icon: "/settings-icons/autoquit.svg", color: true },
  { id: "focus", label: "Focus", icon: "/inbuilt/focus.svg", color: true },
  // only in builds that have the notch (`notchAvailable` from the backend)
  { id: "notch", label: "Notch", icon: "/settings-icons/notch.svg" },
  // pinned to the foot of the sidebar
  { id: "about", label: "About", icon: "/settings-icons/about.svg", bottom: true },
];

export function PaneIcon({ icon, size = 22, className }) {
  return <img src={icon} alt="" width={size} height={size} draggable={false} className={cx("shrink-0", className)} />;
}

function PaneButton({ pane, selected, onSelect }) {
  return (
    <li>
      <button
        type="button"
        onClick={() => onSelect(pane.id)}
        aria-current={selected ? "page" : undefined}
        className={cx(
          "flex h-[36px] w-full items-center gap-2.5 rounded-[5px] pr-2 pl-1 text-left text-[13px]",
          selected ? "bg-fill-strong text-label" : "text-label hover:bg-fill",
        )}
      >
        <PaneIcon icon={pane.icon} size={26} className={cx(!pane.color && "grayscale")} />
        <span className="truncate">{pane.label}</span>
      </button>
    </li>
  );
}

export function Sidebar({ active, onSelect, panes = PANES }) {
  const list = (items) =>
    items.map((pane) => <PaneButton key={pane.id} pane={pane} selected={pane.id === active} onSelect={onSelect} />);
  return (
    <nav aria-label="Settings sections" className="flex w-[228px] shrink-0 flex-col border-r-[0.5px] border-separator-strong bg-sidebar">
      <ul className="flex flex-col gap-1 px-2.5 pt-4">{list(panes.filter((p) => !p.bottom))}</ul>
      <ul className="mt-auto flex flex-col gap-1 px-2.5 pb-4">{list(panes.filter((p) => p.bottom))}</ul>
    </nav>
  );
}
