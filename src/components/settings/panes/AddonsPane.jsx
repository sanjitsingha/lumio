import { useEffect, useRef, useState } from "react";
import { ArrowDownUp, ArrowLeft, Check, LoaderCircle, Search, X } from "lucide-react";
import { Button, Group, Row } from "../../common/controls";
import { MenuButton } from "../../common/Menu";
import { PANES, PaneIcon } from "../Sidebar";
import { cx } from "../../../utils/cx";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { useDownloadAny } from "../../../hooks/useDownloadAny";
import { usePlatform } from "../../../hooks/usePlatform";
import { api, errorMessage } from "../../../services/tauri";
import { setupLine } from "../../../utils/downloadAny";
import { CLICK_WITH_KEYBOARD, DEFAULT_HOTKEY } from "../../../utils/keyClick";

const pane = PANES.find((p) => p.id === "addons");
/** The apps, in the sidebar's order. */
const APPS = PANES.filter((p) => p.app);
/**
 * What Addons tells of each app: what it is (in the words Spotlight shows under
 * its name, `search/inbuilt.rs`), what it does, its features and its price.
 */
const ADDONS = {
  autoquit: {
    about: "Quit Apps Automatically",
    price: "Free",
    description:
      "Auto Quit closes the apps you choose when you are done with them, so they do not stay open in the background. Choose the apps, and for each one when Lummo should quit it.",
    features: [
      ["Not used for a while", "Quits an app you have not used for the time you set."],
      ["Open too long", "Quits an app once it has been open for the time you set."],
      ["When you are away", "Quits an app when you have been away from the computer for a while."],
      ["At a set time", "Quits an app at the time of day you choose."],
      ["Completion sound", "Plays a chime when Lummo quits an app."],
    ],
  },
  focus: {
    about: "Focus Timer",
    price: "Free",
    description:
      "Focus is a timer for the work in front of you. Name what you are working on, choose how long, and start. It keeps going when the Settings window is closed, and tells you when the time is up.",
    features: [
      ["Name your session", "Write what you are working on before you start."],
      ["Any length", "Pick a ready-made length or type the minutes yourself."],
      ["Pause and resume", "Pause, go on or end a session at any time."],
      ["Sound alert", "A notification says when the time is up, with a chime unless you turn it off."],
      ["From Spotlight", "Search for Focus in Spotlight to start a session."],
    ],
  },
  downloadany: {
    about: "YouTube Downloader",
    price: "Free",
    description:
      "Download Any saves a YouTube video at any size it has, its sound as an MP3, or its thumbnail. Paste a link, choose what to save, and find it in your download folder.",
    features: [
      ["Any size", "Save a video at any size YouTube has it in."],
      ["Sound as MP3", "Save only the sound of a video, as an MP3."],
      ["Thumbnails", "Save the picture a video shows before it plays."],
      ["Straight from Spotlight", "Copy a link and open Download Any from Spotlight."],
      ["Download history", "Find, open or show in its folder everything you have downloaded."],
    ],
  },
  supersnippet: {
    about: "Text Expander",
    price: "Free",
    description:
      "Super Snippet keeps text you use often, such as replies, addresses and code, and puts it in for you, filled in with the date, the clipboard and values you type.",
    features: [
      ["Keywords", "Type a snippet's keyword in another app and it turns into the snippet."],
      ["Placeholders", "Fill a snippet in with the date, the clipboard, values you type and where the cursor goes."],
      ["Formatting", "Bold, italic, underline, strikethrough and links."],
      ["Tags and pins", "Sort snippets with tags and pin the ones you use most."],
    ],
  },
  keyclick: {
    about: "Click with the Keyboard",
    price: "Free",
    description:
      "Key Click puts a short label on every button, link, tab and field of the window in front. Type a label and Lummo clicks it, so you can use your apps without reaching for the mouse.",
    features: [
      ["Any app", "Works in file managers, settings, office apps, browsers and most other apps."],
      ["A letter or two", "Labels use the keys under your fingers, so any click is a keystroke or two away."],
      ["Right-click too", "Hold Shift as you type a label to right-click what it is on."],
      ["Menus", "Open a menu, press the hotkey again, and its items get labels too."],
      ["Your hotkey", "Press Ctrl+Alt+Space in any app, or choose your own hotkey."],
    ],
  },
};
/** The hotkey an app gets when it is installed, if it has none and the hotkey is free. */
const INSTALL_HOTKEYS = { keyclick: [CLICK_WITH_KEYBOARD, DEFAULT_HOTKEY] };
// Every app is built into Lummo and installed unless it was uninstalled
// (Settings → its page → Uninstall), which `addons.removed` keeps; Key Click
// is not installed until it is installed here (`addons.offered`).
/** The app whose page is open, kept while other pages are shown. */
let keptOpen = null;

/**
 * The orders the list can be in. No app has a date it was added or a count of
 * its users yet, so the first two keep the sidebar's order for now.
 */
const SORTS = [
  { id: "recent", label: "Recently Added", sort: (apps) => apps },
  { id: "popular", label: "Most Popular", sort: (apps) => apps },
  { id: "az", label: "A–Z", sort: (apps) => [...apps].sort((a, b) => a.label.localeCompare(b.label)) },
];
/** The order chosen, kept while other pages are shown. */
let keptSort = "recent";

/** Takes the place of the tick in the menu's other entries, so their names line up. */
function NoTick({ size }) {
  return <span aria-hidden style={{ width: size }} className="shrink-0" />;
}

/** Every word typed is in the app's name or what it is. */
function matches(app, query) {
  const text = `${app.label} ${ADDONS[app.id]?.about ?? ""}`.toLowerCase();
  return query.toLowerCase().split(/\s+/).filter(Boolean).every((word) => text.includes(word));
}

/** The search field of the Spotlight page's command list, narrower. */
function SearchField({ value, onChange }) {
  const input = useRef(null);
  return (
    <div className="flex h-[28px] w-[220px] items-center gap-1.5 rounded-[5px] bg-fill px-2 text-secondary focus-within:ring-1 focus-within:ring-white/35">
      <Search size={13} aria-hidden className="shrink-0" />
      <input
        ref={input}
        type="text"
        aria-label="Search addons"
        placeholder="Search addons"
        value={value}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && value) {
            e.stopPropagation();
            onChange("");
          }
        }}
        className="min-w-0 flex-1 bg-transparent text-[12.5px] text-label outline-none placeholder:text-tertiary"
      />
      {value && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => {
            onChange("");
            input.current.focus();
          }}
          className="shrink-0 hover:text-label"
        >
          <X size={13} />
        </button>
      )}
    </div>
  );
}

/** An app's page in Addons: what it is and does, its price, and installing it. */
function AddonPage({ app, onBack, onOpen }) {
  const info = ADDONS[app.id] ?? { about: "", price: "Free", description: "", features: [] };
  const settings = useSettings();
  const update = useUpdateSettings();
  const removed = settings?.addons?.removed ?? [];
  // Download Any is installed once its tools (yt-dlp, FFmpeg, QuickJS) are there too
  const [tools] = useDownloadAny();
  const needsTools = app.id === "downloadany" && tools && !tools.ready;
  const settingUp = app.id === "downloadany" && tools?.setup?.state === "running";
  const [installing, setInstalling] = useState(false);
  const [problem, setProblem] = useState(null);
  const isInstalled = !removed.includes(app.id) && !needsTools && !installing && !settingUp;
  // back in the sidebar and Spotlight, with the data it kept
  const listed = () => update({ addons: { removed: removed.filter((r) => r !== app.id) } });
  const install = async () => {
    setProblem(null);
    setInstalling(true);
    if (needsTools) {
      // the real download of its tools, which can take a while
      try {
        await api.setUpDownloadAny();
      } catch (e) {
        setProblem(errorMessage(e));
        setInstalling(false);
      }
      return;
    }
    // the others are part of Lummo already: a moment, then they are there
    setTimeout(async () => {
      await listed();
      const [slot, hotkey] = INSTALL_HOTKEYS[app.id] ?? [];
      // a hotkey taken by another command, or by another app, is left to the user to choose
      if (slot && !settings?.shortcuts?.bindings?.[slot]) await api.setShortcut(slot, hotkey).catch(() => {});
      setInstalling(false);
    }, 1200);
  };
  // the tools are in: Download Any is installed
  useEffect(() => {
    if (!installing || app.id !== "downloadany" || !tools) return;
    if (tools.ready) {
      listed();
      setInstalling(false);
    } else if (tools.setup?.state === "failed") {
      setProblem(tools.setup.message || "The tools could not be downloaded.");
      setInstalling(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only when the tools change
  }, [tools, installing]);
  const busy = installing || settingUp;
  const progress = settingUp && tools.setup.total ? tools.setup.done / tools.setup.total : null;
  return (
    <div>
      <button
        type="button"
        onClick={onBack}
        aria-label="Back to Addons"
        className="-ml-1.5 mb-5 flex h-[26px] items-center gap-1 rounded-[6px] px-1.5 text-[12.5px] text-secondary hover:bg-fill-strong hover:text-label"
      >
        <ArrowLeft size={15} aria-hidden />
        Addons
      </button>
      <div className="mb-6 flex items-center gap-4 px-1">
        <PaneIcon icon={app.icon} size={80} />
        <div className="min-w-0 flex-1">
          <h1 className="text-[20px] font-semibold tracking-[-0.01em] text-label">{app.label}</h1>
          {info.about && <p className="mt-0.5 text-[12px] text-secondary">{info.about}</p>}
        </div>
        {/* the price under the button, as in an app store */}
        <div className="flex shrink-0 flex-col items-center gap-1">
          {busy ? (
            <span className="flex h-[26px] min-w-[76px] items-center justify-center gap-1.5 rounded-[5px] bg-fill-strong px-3 text-[12.5px] text-label" role="status">
              <LoaderCircle size={13} className="animate-spin" aria-hidden />
              {progress != null ? `${Math.round(progress * 100)}%` : "Installing"}
            </span>
          ) : isInstalled ? (
            <button
              type="button"
              onClick={() => onOpen(app.id)}
              className="h-[26px] min-w-[76px] rounded-[5px] bg-fill-strong px-3.5 text-[12.5px] font-medium text-accent hover:brightness-110"
            >
              Open
            </button>
          ) : (
            <button
              type="button"
              onClick={install}
              className="h-[26px] min-w-[76px] rounded-[5px] bg-accent px-3.5 text-[12.5px] font-medium text-on-accent hover:brightness-110"
            >
              Install
            </button>
          )}
          <span className="flex max-w-[220px] items-center gap-1 text-right text-[11px] text-secondary tabular-nums">
            {isInstalled && <Check size={11} aria-hidden />}
            {settingUp ? setupLine(tools.setup) : busy ? "Installing…" : isInstalled ? "Installed" : info.price}
          </span>
          {problem && <span className="max-w-[220px] text-right text-[11px] leading-[14px] text-danger">{problem}</span>}
        </div>
      </div>
      <Group title="About">
        <p className="px-3.5 py-3 text-[12.5px] leading-[18px] text-label">{info.description}</p>
      </Group>
      <Group title="Features">
        {info.features.map(([name, text]) => (
          <Row key={name} label={name} description={text} />
        ))}
      </Group>
    </div>
  );
}

/**
 * Addons, Lummo's marketplace: apps such as Super Snippet and Download Any will
 * no longer come preinstalled but are installed from here. Open shows an app's
 * page, where it is installed.
 */
export default function AddonsPane({ onOpen }) {
  const [query, setQuery] = useState("");
  const [sortId, setSortId] = useState(keptSort);
  const [openId, setOpenIdNow] = useState(keptOpen);
  const sort = SORTS.find((s) => s.id === sortId);
  const choose = (id) => {
    keptSort = id;
    setSortId(id);
  };
  const setOpenId = (id) => {
    keptOpen = id;
    setOpenIdNow(id);
  };
  // the apps this copy of Lummo has (the Store's leaves out Download Any)
  const unavailable = usePlatform()?.unavailableApps ?? [];
  const apps = APPS.filter((app) => !unavailable.includes(app.id));
  const shown = sort.sort(apps.filter((app) => matches(app, query)));

  const opened = apps.find((app) => app.id === openId);
  if (opened) return <AddonPage app={opened} onBack={() => setOpenId(null)} onOpen={onOpen} />;

  return (
    <div>
      <div className="flex flex-col items-center pt-8 pb-8 text-center">
        <PaneIcon icon={pane.icon} size={96} />
        <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
        <p className="mt-1 text-[12px] text-secondary">Apps you can add to Lummo, like Super Snippet and Auto Quit. Install the ones you want and use them.</p>
      </div>
      <div className="mb-3 flex items-center justify-between gap-3 px-1">
        <div className="flex items-center gap-2">
          {/* as the sidebar's "Applications" heading */}
          <h2 className="text-[11px] font-medium text-secondary">{sort.label}</h2>
          <span aria-hidden className="h-3 w-px bg-separator-strong" />
          <MenuButton
            label="Sort"
            menuLabel="Sort addons"
            title="Sort"
            entries={SORTS.map((s) => ({ label: s.label, icon: s.id === sortId ? Check : NoTick, onSelect: () => choose(s.id) }))}
            className={(open) =>
              cx(
                "flex h-[20px] w-[20px] items-center justify-center rounded-[4px] text-secondary hover:bg-fill-strong hover:text-label",
                open && "bg-fill-strong text-label",
              )
            }
          >
            <ArrowDownUp size={13} aria-hidden />
          </MenuButton>
        </div>
        <SearchField value={query} onChange={setQuery} />
      </div>
      <Group>
        {shown.map((app) => (
          <div key={app.id} className="flex items-center gap-3 px-3.5 py-2.5">
            <PaneIcon icon={app.icon} size={40} />
            <div className="min-w-0 flex-1">
              <div className="text-[13px] text-label">{app.label}</div>
              {ADDONS[app.id]?.about && <div className="mt-0.5 text-[11.5px] leading-[15px] font-light text-secondary">{ADDONS[app.id].about}</div>}
            </div>
            <span className="shrink-0 text-[12px] text-secondary">{ADDONS[app.id]?.price ?? "Free"}</span>
            <Button variant="primary" onClick={() => setOpenId(app.id)}>
              Open
            </Button>
          </div>
        ))}
        {shown.length === 0 && <div className="px-3.5 py-3 text-[12px] text-secondary">No addon has that name</div>}
      </Group>
    </div>
  );
}
