import { cx } from "../../utils/cx";

export const PANES = [
  { id: "general", label: "General", icon: "/settings-icons/general.png" },
  { id: "spotlight", label: "Spotlight", icon: "/settings-icons/spotlight-beam.png" },
  { id: "capslock", label: "Caps Indicator", icon: "/settings-icons/capslock.png" },
  { id: "shortcuts", label: "Shortcut", icon: "/settings-icons/shortcuts.png" },
  { id: "ai", label: "AI", icon: "/settings-icons/ai.png" },
  // set apart from the pages around it
  { id: "addons", label: "Addons", icon: "/settings-icons/addons-grid.png", spaced: true },
  // only in builds that have the notch (`notchAvailable` from the backend)
  { id: "notch", label: "Notch", icon: "/settings-icons/notch.svg" },
  // apps that are part of Lummo, under their own heading; they keep their colour,
  // where the other icons are shown in gray
  { id: "autoquit", label: "Auto Quit", icon: "/inbuilt/autoquit.png", color: true, app: true },
  // hidden for now: Focus's page and code stay, only its place here is taken away
  // { id: "focus", label: "Focus", icon: "/inbuilt/focus.svg", color: true, app: true },
  { id: "downloadany", label: "Download Any", icon: "/inbuilt/downloadany.png", color: true, app: true },
  { id: "supersnippet", label: "Super Snippet", icon: "/inbuilt/supersnippet.png", color: true, app: true },
  // not installed until Addons installs it (`addons.offered` in the settings)
  { id: "keyclick", label: "Key Click", icon: "/inbuilt/keyclick.svg", color: true, app: true },
  // pinned to the foot of the sidebar
  { id: "about", label: "About", icon: "/settings-icons/about.svg", bottom: true },
];

export function PaneIcon({ icon, size = 22, className }) {
  return <img src={icon} alt="" width={size} height={size} draggable={false} className={cx("shrink-0 object-contain", className)} />;
}

function PaneButton({ pane, selected, onSelect }) {
  return (
    <li className={cx(pane.spaced && "my-5")}>
      <button
        type="button"
        onClick={() => onSelect(pane.id)}
        aria-current={selected ? "page" : undefined}
        className={cx(
          "flex h-[36px] w-full items-center gap-2.5 rounded-[5px] pr-2 pl-1 text-left text-[13px]",
          selected ? "bg-fill-strong text-label" : "text-label hover:bg-fill",
        )}
      >
        <PaneIcon icon={pane.icon} size={30} className={cx(!pane.color && "grayscale")} />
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
      <ul className="flex flex-col gap-1 px-2.5 pt-4">{list(panes.filter((p) => !p.bottom && !p.app))}</ul>
      <h2 className="px-3.5 pt-5 pb-1.5 text-[11px] font-medium text-secondary">Applications</h2>
      <ul className="flex flex-col gap-1 px-2.5">{list(panes.filter((p) => p.app))}</ul>
      <ul className="mt-auto flex flex-col gap-1 px-2.5 pb-4">{list(panes.filter((p) => p.bottom))}</ul>
    </nav>
  );
}
