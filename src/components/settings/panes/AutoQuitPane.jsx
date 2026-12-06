import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { motion } from "framer-motion";
import { ArrowLeft, ChevronRight, Clock, Plus, Search, X } from "lucide-react";
import { Group, Select, ToggleRow, placeMenu } from "../../common/controls";
import { PANES, PaneIcon } from "../Sidebar";
import { ResultIcon } from "../../spotlight/ResultIcon";
import { AppShortcuts } from "../CommandGroups";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { api } from "../../../services/tauri";
import { DEFAULT_RULE, HOUR_OPTIONS, appStatus, clockName, durationOptions, minuteOptions } from "../../../utils/autoQuit";
import { cx } from "../../../utils/cx";

const WHEN = [
  { value: "unused", label: "Not used for" },
  { value: "open", label: "Open for" },
  { value: "away", label: "When away for" },
  { value: "at", label: "At" },
];
const STATUS_EVERY_MS = 5000;
/** Which of Auto Quit's pages shows, kept while other pages are shown. */
let keptView = null;
const pane = PANES.find((p) => p.id === "autoquit");

/** The section's icon and name, above its settings. */
function Header() {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
    </div>
  );
}
const SELECT = "h-[26px] justify-between rounded-[5px] bg-fill px-2.5 hover:bg-fill-strong";

/** Installed apps, as the Shortcut page lists them, Lummo itself left out; read again with `reload`. */
function useApps() {
  const [apps, setApps] = useState(null);
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    api
      .getCommands()
      .then((commands) =>
        setApps(
          commands
            .filter((r) => r.id.startsWith("app:") && r.title !== "Lummo")
            .map((r) => ({ key: r.id.slice(4), name: r.title, icon: r.icon })),
        ),
      )
      .catch(() => setApps([]));
  }, [asked]);
  return [apps, () => setAsked((n) => n + 1)];
}

/** Which of the chosen apps are open, kept up to date while the page shows. */
function useStatus(rules) {
  const [status, setStatus] = useState(null);
  const [now, setNow] = useState(Date.now);
  const count = rules.length;
  useEffect(() => {
    const load = () => {
      setNow(Date.now());
      api.getAutoQuitStatus().then(setStatus).catch(() => {});
    };
    load();
    const timer = setInterval(load, STATUS_EVERY_MS);
    return () => clearInterval(timer);
  }, [count]);
  return { status, now };
}

/** Where "At" starts: the next five-minute mark after now, so that choosing it does not quit the app at once. */
const nowOfDay = () => {
  const now = new Date();
  return ((Math.floor((now.getHours() * 60 + now.getMinutes()) / 5) + 1) * 5) % (24 * 60);
};

const ROW = 32;
const ROWS_SHOWN = 5;

/** How far a touchpad moves for one step; a mouse wheel's notch is always one. */
const WHEEL_STEP = 40;

/**
 * One column of the time picker: the chosen value sits in the middle band.
 * The wheel and the touchpad move it one value at a time, as do ↑ and ↓.
 */
function Wheel({ label, options, value, onChange }) {
  const list = useRef(null);
  const index = Math.max(0, options.findIndex((o) => o.value === value));
  // the chosen value in the middle, also as soon as the column opens
  useLayoutEffect(() => {
    list.current?.scrollTo({ top: index * ROW, behavior: list.current.dataset.ready ? "smooth" : "instant" });
    if (list.current) list.current.dataset.ready = "1";
  }, [index]);
  const step = (delta) => onChange(options[Math.min(options.length - 1, Math.max(0, index + delta))].value);
  // the wheel handler is added once; it steps from the latest value
  const stepRef = useRef(step);
  stepRef.current = step;
  useEffect(() => {
    const el = list.current;
    let pending = 0;
    const onWheel = (e) => {
      e.preventDefault();
      // a mouse wheel's notch is one step, however far the system would scroll for it
      if (e.deltaMode !== 0 || Math.abs(e.deltaY) >= 50) {
        stepRef.current(Math.sign(e.deltaY));
        return;
      }
      pending += e.deltaY;
      while (Math.abs(pending) >= WHEEL_STEP) {
        stepRef.current(Math.sign(pending));
        pending -= Math.sign(pending) * WHEEL_STEP;
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);
  return (
    <div className="flex flex-1 flex-col items-center">
      <div className="mb-1 text-[11px] text-secondary">{label}</div>
      <div
        ref={list}
        role="listbox"
        aria-label={label}
        tabIndex={0}
        onKeyDown={(e) => {
          const delta = { ArrowDown: 1, ArrowUp: -1 }[e.key];
          if (delta) {
            e.preventDefault();
            step(delta);
          }
        }}
        style={{ height: ROW * ROWS_SHOWN, paddingBlock: ROW * Math.floor(ROWS_SHOWN / 2) }}
        className="w-full overflow-hidden rounded-[6px] outline-none"
      >
        {options.map((o) => (
          <button
            key={o.value}
            type="button"
            role="option"
            aria-selected={o.value === value}
            onClick={() => onChange(o.value)}
            style={{ height: ROW }}
            className={cx(
              "relative z-10 block w-full text-center tabular-nums",
              o.value === value ? "text-[16px] font-semibold text-label" : "text-[14px] text-secondary hover:text-label",
            )}
          >
            {o.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/**
 * A time of day on the 24-hour clock (`value`, minutes after midnight): a
 * button showing it, which opens a picker like a date picker's: the time
 * large, hours and minutes in two columns, Cancel and Set.
 */
function TimePicker({ label, value, onChange }) {
  const button = useRef(null);
  const panel = useRef(null);
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState(null);
  // what is chosen in the picker, until Set
  const [draft, setDraft] = useState(value);
  const hour = Math.floor(draft / 60);
  const minute = draft % 60;

  useLayoutEffect(() => {
    if (open) setPlace(placeMenu(button.current, panel.current));
  }, [open]);

  useEffect(() => {
    if (!open) return undefined;
    const close = () => setOpen(false);
    const onPress = (e) => !panel.current?.contains(e.target) && !button.current?.contains(e.target) && close();
    const onKey = (e) => {
      if (e.key === "Escape") close();
      if (e.key === "Enter") {
        onChange(draft);
        close();
      }
    };
    const onScroll = (e) => !panel.current?.contains(e.target) && close();
    document.addEventListener("pointerdown", onPress);
    document.addEventListener("keydown", onKey);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("pointerdown", onPress);
      document.removeEventListener("keydown", onKey);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("blur", close);
    };
  }, [open, draft, onChange]);

  return (
    <>
      <button
        ref={button}
        type="button"
        aria-label={label}
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => {
          setDraft(value);
          setPlace(null);
          setOpen((o) => !o);
        }}
        className={`${SELECT} flex w-[112px] shrink-0 items-center gap-1.5 text-[12.5px] text-label`}
      >
        <Clock size={13} className="shrink-0 text-secondary" aria-hidden />
        <span className="flex-1 text-left tabular-nums">{clockName(value)}</span>
      </button>
      {open &&
        createPortal(
          <motion.div
            ref={panel}
            role="dialog"
            aria-label={label}
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.12 }}
            style={place ?? { left: 0, top: 0, visibility: "hidden" }}
            className="fixed z-50 w-[220px] rounded-[10px] border-[0.5px] border-separator-strong bg-raised shadow-panel"
          >
            <div className="flex items-center justify-between border-b-[0.5px] border-separator px-4 py-3">
              <span className="text-[11.5px] text-secondary">Quit at</span>
              <span className="text-[22px] font-semibold tabular-nums text-label">{clockName(draft)}</span>
            </div>
            <div className="relative flex gap-2 px-3 pt-2 pb-1">
              {/* the band the chosen values sit in */}
              <div
                aria-hidden
                style={{ top: 8 + 20 + ROW * Math.floor(ROWS_SHOWN / 2), height: ROW }}
                className="pointer-events-none absolute inset-x-3 rounded-[6px] bg-fill-strong"
              />
              <Wheel label="Hour" options={HOUR_OPTIONS} value={hour} onChange={(h) => setDraft(h * 60 + minute)} />
              <div aria-hidden style={{ marginTop: 20 + ROW * Math.floor(ROWS_SHOWN / 2), height: ROW }} className="relative z-10 flex items-center text-[16px] font-semibold text-label">
                :
              </div>
              <Wheel label="Minute" options={minuteOptions(minute)} value={minute} onChange={(m) => setDraft(hour * 60 + m)} />
            </div>
            <div className="flex justify-end gap-2 border-t-[0.5px] border-separator px-3 py-2.5">
              <button type="button" onClick={() => setOpen(false)} className="h-[26px] rounded-[5px] px-3 text-[12.5px] text-label hover:bg-fill-strong">
                Cancel
              </button>
              <button
                type="button"
                onClick={() => {
                  onChange(draft);
                  setOpen(false);
                }}
                className="h-[26px] rounded-[5px] bg-accent px-3.5 text-[12.5px] font-medium text-on-accent hover:brightness-110"
              >
                Set
              </button>
            </div>
          </motion.div>,
          document.body,
        )}
    </>
  );
}

function RuleRow({ rule, app, status, now, onChange, onRemove }) {
  const name = app?.name ?? rule.app.replace(/\.desktop$/, "");
  const at = rule.at ?? DEFAULT_RULE.at;
  return (
    <div className="flex min-h-[52px] items-center gap-3 px-3.5 py-2">
      <span className="flex size-6 shrink-0 items-center justify-center">
        <ResultIcon icon={app?.icon ?? { type: "symbol", name: "app-window" }} size={24} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13px] text-label">{name}</div>
        <div className="truncate text-[11.5px] leading-[15px] text-secondary">{appStatus(rule, status, now)}</div>
      </div>
      <Select label={`When to quit ${name}`} value={rule.when} options={WHEN} onChange={(when) => onChange(when === "at" ? { ...rule, when, at: nowOfDay() } : { ...rule, when })} buttonClassName={`${SELECT} w-[124px]`} />
      {/* the time, after the condition */}
      {rule.when === "at" ? (
        <TimePicker label={`Time to quit ${name}`} value={at} onChange={(next) => onChange({ ...rule, at: next })} />
      ) : (
        <Select
          label={`How long for ${name}`}
          value={rule.minutes}
          options={durationOptions(rule.minutes)}
          onChange={(minutes) => onChange({ ...rule, minutes })}
          buttonClassName={`${SELECT} w-[112px]`}
        />
      )}
      <button
        type="button"
        aria-label={`Remove ${name}`}
        title="Remove"
        onClick={onRemove}
        className="flex size-[26px] shrink-0 items-center justify-center rounded-[5px] bg-fill text-label hover:bg-fill-strong"
      >
        <X size={14} strokeWidth={2.25} />
      </button>
    </div>
  );
}

/** Installed apps to choose from, in a popup over the page, with a search field. */
function AppPicker({ apps, onPick, onClose }) {
  const [query, setQuery] = useState("");
  const input = useRef(null);
  useEffect(() => input.current?.focus(), []);
  // each word typed starts a word of the name
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = (apps ?? []).filter((a) => {
    const parts = a.name.toLowerCase().split(/[\s\-_.]+/);
    return words.every((w) => parts.some((part) => part.startsWith(w)));
  });
  return createPortal(
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: 0.12 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6"
    >
      <motion.div
        role="dialog"
        aria-modal="true"
        aria-label="Add App"
        initial={{ scale: 0.97 }}
        animate={{ scale: 1 }}
        transition={{ duration: 0.12 }}
        className="flex max-h-full w-[420px] flex-col overflow-hidden rounded-[10px] border-[0.5px] border-separator-strong bg-raised shadow-panel"
      >
        <div className="flex items-center justify-between px-4 pt-4 pb-3">
          <h2 className="text-[14px] font-semibold text-label">Add App</h2>
          <button
            type="button"
            aria-label="Close"
            onClick={onClose}
            className="flex size-[26px] items-center justify-center rounded-[5px] bg-fill text-label hover:bg-fill-strong"
          >
            <X size={14} strokeWidth={2.25} />
          </button>
        </div>
        <div className="px-4 pb-3">
          <div className="flex h-[30px] items-center gap-1.5 rounded-[6px] bg-fill px-2.5 text-secondary focus-within:ring-1 focus-within:ring-white/35">
            <Search size={13} aria-hidden className="shrink-0" />
            <input
              ref={input}
              aria-label="Search apps"
              placeholder="Search apps"
              value={query}
              spellCheck={false}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && shown[0] && onPick(shown[0])}
              className="min-w-0 flex-1 bg-transparent text-[12.5px] text-label outline-none placeholder:text-tertiary"
            />
          </div>
        </div>
        <div role="listbox" aria-label="Apps" className="scroll-area h-[340px] max-h-[60vh] border-t-[0.5px] border-separator py-1">
          {apps === null ? null : shown.length === 0 ? (
            <div className="px-4 py-3 text-[12px] text-secondary">{apps.length ? "No app has that name" : "Every app is already added"}</div>
          ) : (
            shown.map((app) => (
              <button
                key={app.key}
                type="button"
                role="option"
                aria-selected={false}
                onClick={() => onPick(app)}
                className="flex h-[38px] w-full items-center gap-2.5 px-4 text-left hover:bg-fill-strong"
              >
                <ResultIcon icon={app.icon} size={22} />
                <span className="truncate text-[13px] text-label">{app.name}</span>
              </button>
            ))
          )}
        </div>
      </motion.div>
    </motion.div>,
    document.body,
  );
}

/**
 * Auto Quit: apps that Lummo quits when they were not used, or were open,
 * for the time chosen for each.
 */
export default function AutoQuitPane({ openAt = null }) {
  const settings = useSettings();
  const update = useUpdateSettings();
  const rules = useMemo(() => settings?.autoQuit?.rules ?? [], [settings]);
  const [apps, reloadApps] = useApps();
  const { status, now } = useStatus(rules);
  const [picking, setPicking] = useState(false);
  const byKey = useMemo(() => new Map((apps ?? []).map((a) => [a.key, a])), [apps]);
  const save = (next) => update({ autoQuit: { rules: next } });
  const enabled = settings?.autoQuit?.enabled ?? true;
  // the main page or the apps' page, kept while other pages are shown
  const [view, setViewNow] = useState(keptView);
  const setView = (next) => {
    keptView = next;
    setViewNow(next);
  };
  // the page asked for by a hotkey or an alias: Apps to Quit
  useEffect(() => {
    if (openAt?.view === "apps") setView("apps");
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new request
  }, [openAt?.at]);

  if (status && !status.supported) {
    return (
      <div>
        <Header />
        <Group title="Quit apps automatically">
          <div className="px-3.5 py-3 text-[12.5px] text-secondary">Auto Quit is not available on this system.</div>
        </Group>
      </div>
    );
  }

  const left = apps?.filter((a) => !rules.some((r) => r.app === a.key)) ?? null;
  const home = (
    <div>
      <Header />
      <Group title="Auto Quit">
        <ToggleRow label="Enable Auto Quit" checked={enabled} onChange={(on) => update({ autoQuit: { enabled: on } })} />
        <ToggleRow
          label="Completion Sound"
          description="Play a chime when Lummo quits an app."
          checked={settings?.autoQuit?.completionSound ?? true}
          onChange={(completionSound) => update({ autoQuit: { completionSound } })}
        />
      </Group>
      <Group title="Actions">
        <button
          type="button"
          onClick={() => setView("apps")}
          className="flex min-h-[44px] w-full items-center gap-2.5 px-3.5 py-2.5 text-left hover:bg-fill"
        >
          <PaneIcon icon={pane.icon} size={20} />
          <span className="mr-auto min-w-0 truncate text-[13px] text-label">Apps to Quit</span>
          <ChevronRight size={15} className="shrink-0 text-tertiary" aria-hidden />
        </button>
      </Group>
      <AppShortcuts
        commands={[
          { id: "lummo:autoquit", title: "Open Auto Quit" },
          { id: "lummo:autoquit/apps", title: "Apps to Quit" },
        ]}
      />
    </div>
  );

  // the apps and their rules, on a page of their own
  if (view !== "apps") return home;
  return (
    <div>
      <div className="mb-5 flex items-center gap-2 pt-1">
        <button
          type="button"
          onClick={() => setView(null)}
          aria-label="Back to Auto Quit"
          title="Back"
          className="flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-secondary hover:bg-fill-strong hover:text-label"
        >
          <ArrowLeft size={16} aria-hidden />
        </button>
        <h2 className="text-[15px] font-semibold text-label">Apps to Quit</h2>
        <button
          type="button"
          onClick={() => {
            // apps installed since the page opened are offered too
            reloadApps();
            setPicking(true);
          }}
          className="ml-auto flex h-[30px] items-center gap-1.5 rounded-[7px] px-3 text-[12.5px] font-medium text-accent hover:bg-fill-strong"
        >
          <Plus size={14} strokeWidth={2.25} aria-hidden />
          Add App
        </button>
      </div>
      <Group>
        {rules.length === 0 && (
          <div className="px-3.5 py-3 text-[12.5px] leading-[17px] text-secondary">
            Choose apps that Lummo should quit for you: when you have not used them for a while, after they have been open for some time, when you are away from the computer, or at a time of day.
          </div>
        )}
        {rules.map((rule, i) => (
          <RuleRow
            key={rule.app}
            rule={rule}
            app={byKey.get(rule.app)}
            status={status?.apps.find((s) => s.app === rule.app)}
            now={now}
            onChange={(changed) => save(rules.map((r, j) => (j === i ? changed : r)))}
            onRemove={() => save(rules.filter((_, j) => j !== i))}
          />
        ))}
      </Group>
      {picking && (
        <AppPicker
          apps={left}
          onClose={() => setPicking(false)}
          onPick={(app) => {
            save([...rules, { app: app.key, ...DEFAULT_RULE }]);
            setPicking(false);
          }}
        />
      )}
      {!enabled && <p className="mb-3 px-1 text-[12px] text-secondary">Auto Quit is turned off: these rules wait until it is on again.</p>}
      <p className="-mt-3 px-1 text-[11.5px] leading-[16px] font-light text-secondary">
        Lummo waits until you leave an app before it quits it for not being used or being open too long; when you are away, or at the time you set, it quits it right then. It asks the app to quit, as logging out does, so an app that keeps unsaved work only in memory may lose it.
      </p>
    </div>
  );
}
