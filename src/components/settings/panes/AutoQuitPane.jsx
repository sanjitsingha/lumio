import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { motion } from "framer-motion";
import { Plus, Search, X } from "lucide-react";
import { Group, Select } from "../../common/controls";
import { PANES, PaneIcon } from "../Sidebar";
import { ResultIcon } from "../../spotlight/ResultIcon";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { api } from "../../../services/tauri";
import { DEFAULT_RULE, appStatus, durationOptions, timeOptions } from "../../../utils/autoQuit";

const WHEN = [
  { value: "unused", label: "Not used for" },
  { value: "open", label: "Open for" },
  { value: "away", label: "When away for" },
  { value: "at", label: "At" },
];
const STATUS_EVERY_MS = 5000;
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

function RuleRow({ rule, app, status, now, onChange, onRemove }) {
  const name = app?.name ?? rule.app.replace(/\.desktop$/, "");
  return (
    <div className="flex min-h-[52px] items-center gap-3 px-3.5 py-2">
      <span className="flex size-6 shrink-0 items-center justify-center">
        <ResultIcon icon={app?.icon ?? { type: "symbol", name: "app-window" }} size={24} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13px] text-label">{name}</div>
        <div className="truncate text-[11.5px] leading-[15px] text-secondary">{appStatus(rule, status, now)}</div>
      </div>
      <Select label={`When to quit ${name}`} value={rule.when} options={WHEN} onChange={(when) => onChange({ ...rule, when })} buttonClassName={`${SELECT} w-[124px]`} />
      {/* the time, after the condition */}
      {rule.when === "at" ? (
        <Select
          label={`When to quit ${name}`}
          value={rule.at ?? DEFAULT_RULE.at}
          options={timeOptions(rule.at ?? DEFAULT_RULE.at)}
          onChange={(at) => onChange({ ...rule, at })}
          buttonClassName={`${SELECT} w-[112px]`}
        />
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-6"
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
export default function AutoQuitPane() {
  const settings = useSettings();
  const update = useUpdateSettings();
  const rules = useMemo(() => settings?.autoQuit?.rules ?? [], [settings]);
  const [apps, reloadApps] = useApps();
  const { status, now } = useStatus(rules);
  const [picking, setPicking] = useState(false);
  const byKey = useMemo(() => new Map((apps ?? []).map((a) => [a.key, a])), [apps]);
  const save = (next) => update({ autoQuit: { rules: next } });

  if (status && !status.supported) {
    return (
      <div>
        <Header />
        <Group title="Quit apps automatically">
          <div className="px-3.5 py-3 text-[12.5px] text-secondary">Auto Quit works on Linux for now. It is coming to Windows.</div>
        </Group>
      </div>
    );
  }

  const left = apps?.filter((a) => !rules.some((r) => r.app === a.key)) ?? null;
  return (
    <div>
      <Header />
      <div className="mb-1.5 flex items-center justify-between gap-3 px-1">
        <h3 className="text-[12px] text-secondary">Quit apps automatically</h3>
        <button
          type="button"
          disabled={picking}
          onClick={() => {
            // apps installed since the page opened are offered too
            reloadApps();
            setPicking(true);
          }}
          className="-mr-1 flex h-[24px] items-center gap-1 rounded-[5px] px-2 text-[12px] text-label hover:bg-fill-strong disabled:opacity-40"
        >
          <Plus size={13} aria-hidden />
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
      <p className="-mt-3 px-1 text-[11.5px] leading-[16px] font-light text-secondary">
        Lummo never quits an app while you are using it. It asks the app to quit, as logging out does, so an app that keeps unsaved work only in memory may lose it.
      </p>
    </div>
  );
}
