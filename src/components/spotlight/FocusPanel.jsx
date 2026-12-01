import { forwardRef, useEffect, useImperativeHandle, useRef, useState } from "react";
import { motion } from "framer-motion";
import { Pause, Play, Plus, RotateCcw, Square } from "lucide-react";
import { api, errorMessage } from "../../services/tauri";
import { cx } from "../../utils/cx";
import { MAX_TITLE, PRESETS, clock, minutesOf, parseMinutes, presetName, sessionDetails, stepMinutes, timeLeft } from "../../utils/focus";
import { Switch } from "../common/controls";
import { ResultIcon } from "./ResultIcon";

const BODY_HEIGHT = 200;
const RING = 146;
const STROKE = 8;
const RADIUS = (RING - STROKE) / 2;
const AROUND = 2 * Math.PI * RADIUS;

/** Focus has the colour of its icon, also for the switch and what the keyboard is on. */
const COLOR = { "--lm-accent": "#6f5df2", "--color-accent": "#6f5df2" };

/** The time now, kept up to the second while `phase` runs. */
function useNow(phase) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (phase?.state !== "running") return undefined;
    let timer;
    const tick = () => {
      const at = Date.now();
      setNow(at);
      // just as a second of what is left is over
      const left = phase.endsAt - at;
      if (left > 0) timer = setTimeout(tick, left % 1000 || 1000);
    };
    tick();
    return () => clearTimeout(timer);
  }, [phase]);
  return now;
}

/** A clock face whose ring is as full as `share`, from 0 to 1. */
function Ring({ share, faint, children }) {
  const circle = { cx: RING / 2, cy: RING / 2, r: RADIUS, fill: "none", strokeWidth: STROKE };
  return (
    <div className="relative flex shrink-0 flex-col items-center justify-center" style={{ width: RING, height: RING }}>
      <svg width={RING} height={RING} aria-hidden className="absolute inset-0 -rotate-90">
        <defs>
          <linearGradient id="focus-ring" x1="0" y1="0" x2="1" y2="1">
            <stop stopColor="#A597FF" />
            <stop offset="1" stopColor="#6A58F0" />
          </linearGradient>
        </defs>
        <circle {...circle} className="stroke-fill-strong" />
        {share > 0 && (
          <circle
            {...circle}
            stroke="url(#focus-ring)"
            strokeLinecap="round"
            strokeDasharray={AROUND}
            strokeDashoffset={AROUND * (1 - share)}
            className={cx(faint && "opacity-45")}
          />
        )}
      </svg>
      {children}
    </div>
  );
}

function Clock({ text, note }) {
  return (
    <>
      <span role="timer" className={cx("relative font-semibold tracking-tight tabular-nums text-label", text.length > 5 ? "text-[25px] leading-[32px]" : "text-[34px] leading-[40px]")}>
        {text}
      </span>
      {note && <span className="relative text-[11px] leading-[16px] text-secondary">{note}</span>}
    </>
  );
}

function PanelButton({ icon: Icon, primary = false, type = "button", onClick, children }) {
  return (
    <button
      type={type}
      onClick={onClick}
      className={cx(
        "flex h-[32px] flex-1 items-center justify-center gap-1.5 rounded-[7px] text-[12.5px] font-medium whitespace-nowrap",
        primary ? "bg-accent text-white hover:brightness-110" : "bg-fill-strong text-label hover:bg-white/[0.16]",
      )}
    >
      <Icon size={13} strokeWidth={2.25} aria-hidden />
      {children}
    </button>
  );
}

const LABEL = "text-[11px] leading-[16px] text-secondary";
const FIELD = "h-[34px] rounded-[7px] bg-fill text-[13px] text-label outline-none placeholder:text-tertiary focus:bg-fill-strong";

/** The lengths offered; one Tab stop, with ← and → between them. */
function Presets({ minutes, onChoose }) {
  const group = useRef(null);
  const chosen = PRESETS.indexOf(minutes);
  const onKeyDown = (e) => {
    const delta = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!delta) return;
    e.preventDefault();
    const next = Math.min(PRESETS.length - 1, Math.max(0, chosen + delta));
    onChoose(PRESETS[next]);
    group.current.children[next].focus();
  };
  return (
    <div ref={group} role="radiogroup" aria-label="Time" onKeyDown={onKeyDown} className="flex gap-1.5">
      {PRESETS.map((preset, i) => (
        <button
          key={preset}
          type="button"
          role="radio"
          aria-checked={i === chosen}
          tabIndex={i === Math.max(chosen, 0) ? 0 : -1}
          onClick={() => onChoose(preset)}
          className={cx(
            "h-[34px] rounded-[7px] px-3 text-[12.5px] whitespace-nowrap",
            i === chosen ? "bg-accent/35 text-label ring-1 ring-accent ring-inset" : "bg-fill text-secondary hover:bg-fill-strong hover:text-label",
          )}
        >
          {presetName(preset)}
        </button>
      ))}
    </div>
  );
}

/** The minutes, typed; what is no time at all gives way to the last one that was. */
function Minutes({ minutes, onChange }) {
  const [text, setText] = useState(null);
  return (
    <span className={cx(FIELD, "flex items-center gap-1 pr-3 focus-within:bg-fill-strong hover:bg-fill-strong")}>
      <input
        aria-label="Minutes"
        inputMode="numeric"
        autoComplete="off"
        maxLength={3}
        value={text ?? minutes}
        onChange={(e) => {
          setText(e.target.value);
          const typed = parseMinutes(e.target.value);
          if (typed) onChange(typed);
        }}
        onFocus={(e) => e.currentTarget.select()}
        onBlur={() => setText(null)}
        onKeyDown={(e) => (e.key === "ArrowUp" || e.key === "ArrowDown") && setText(null)}
        className="w-[46px] bg-transparent pl-3 text-right text-[13px] tabular-nums outline-none"
      />
      <span className="text-[12.5px] text-secondary">min</span>
    </span>
  );
}

function SoundAlert({ on, onChange }) {
  return (
    <div className="flex items-center gap-3">
      <span className="text-[13px] text-label">Sound alert</span>
      <Switch checked={on} onChange={onChange} label="Sound alert" />
    </div>
  );
}

/** Both columns of the section: what is said on the left, the ring and the buttons on the right. */
function Columns({ left, ring, buttons }) {
  return (
    <>
      <div className="flex min-w-0 flex-1 flex-col justify-between pr-7 pl-[14px]">{left}</div>
      <div className="flex w-[236px] shrink-0 flex-col items-center justify-between border-l border-separator px-5">
        {ring}
        <div className="flex w-full gap-2">{buttons}</div>
      </div>
    </>
  );
}

function NewSession({ state, draft, onDraft, onStart, onSound, titleRef }) {
  const minutes = draft.minutes ?? minutesOf(state.seconds);
  const setMinutes = (next) => onDraft({ ...draft, minutes: next });
  const onKeyDown = (e) => {
    const direction = { ArrowUp: 1, ArrowDown: -1 }[e.key];
    if (!direction) return;
    e.preventDefault();
    setMinutes(stepMinutes(minutes, direction));
  };
  return (
    <form
      style={{ height: BODY_HEIGHT }}
      className="flex"
      onKeyDown={onKeyDown}
      onSubmit={(e) => {
        e.preventDefault();
        onStart(draft.title, minutes * 60);
      }}
    >
      <Columns
        left={
          <>
            <div className="flex flex-col gap-1.5">
              <label htmlFor="focus-title" className={LABEL}>
                Title
              </label>
              <input
                id="focus-title"
                ref={titleRef}
                value={draft.title}
                maxLength={MAX_TITLE}
                placeholder="What are you working on?"
                autoComplete="off"
                spellCheck={false}
                onChange={(e) => onDraft({ ...draft, title: e.target.value })}
                className={cx(FIELD, "w-full px-3")}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <span className={LABEL}>Time</span>
              <div className="flex gap-1.5">
                <Presets minutes={minutes} onChoose={setMinutes} />
                <Minutes minutes={minutes} onChange={setMinutes} />
              </div>
            </div>
            <SoundAlert on={state.sound} onChange={onSound} />
          </>
        }
        ring={
          <Ring share={1}>
            <Clock text={clock(minutes * 60_000)} />
          </Ring>
        }
        buttons={
          <PanelButton icon={Play} type="submit" primary>
            Start
          </PanelButton>
        }
      />
    </form>
  );
}

function CurrentSession({ state, onStart, onPause, onResume, onEnd, onSound }) {
  const { session } = state;
  const { phase } = session;
  const left = timeLeft(phase, useNow(phase));
  const done = phase.state === "done";
  return (
    <div style={{ height: BODY_HEIGHT }} className="flex">
      <Columns
        left={
          <>
            <div className="flex flex-col gap-1">
              <div className="line-clamp-3 text-[20px] leading-[26px] font-semibold break-words text-label">{session.title || "Focus session"}</div>
              <div className="text-[12px] leading-[17px] text-secondary">{sessionDetails(session)}</div>
            </div>
            <SoundAlert on={state.sound} onChange={onSound} />
          </>
        }
        ring={
          <Ring share={done ? 1 : left / (session.seconds * 1000)} faint={phase.state === "paused"}>
            {done ? <Clock text="Done" note="Time’s up" /> : <Clock text={clock(left)} note={phase.state === "paused" ? "Paused" : null} />}
          </Ring>
        }
        buttons={
          done ? (
            <>
              <PanelButton icon={RotateCcw} primary onClick={() => onStart(session.title, session.seconds)}>
                Start again
              </PanelButton>
              <PanelButton icon={Plus} onClick={onEnd}>
                New
              </PanelButton>
            </>
          ) : (
            <>
              {phase.state === "paused" ? (
                <PanelButton icon={Play} primary onClick={onResume}>
                  Resume
                </PanelButton>
              ) : (
                <PanelButton icon={Pause} primary onClick={onPause}>
                  Pause
                </PanelButton>
              )}
              <PanelButton icon={Square} onClick={onEnd}>
                Stop
              </PanelButton>
            </>
          )
        }
      />
    </div>
  );
}

/** What the keyboard does here, at the right of the section's name. */
const HINTS = {
  idle: ["Enter", "to start"],
  running: ["Space", "to pause"],
  paused: ["Space", "to resume"],
  done: ["Enter", "for a new session"],
};

/**
 * Focus, the timer that opens inside Spotlight like an application: a title, a
 * time and the sound alert, then the time left. `ref` hands it the keyboard
 * (`focus`), which `onClose` gives back to the search field; what is typed
 * while a session is shown is a search (`onType`). `draft`, `{ title, minutes }`,
 * is kept outside so that it is still there after Spotlight was closed.
 */
export const FocusPanel = forwardRef(function FocusPanel({ state, draft, onDraft, onClose, onType, onError }, ref) {
  const box = useRef(null);
  const title = useRef(null);
  const busy = useRef(false);
  const phase = state.session?.phase.state ?? "idle";

  const takeKeyboard = () => (title.current ?? box.current)?.focus();
  useImperativeHandle(ref, () => ({ focus: takeKeyboard }));

  // the keyboard goes to the title, or to the section itself once a session is
  // there; later only if the search field was not given it since
  const opened = useRef(false);
  useEffect(() => {
    const active = document.activeElement;
    if (!opened.current || !active || active === document.body || box.current.contains(active)) takeKeyboard();
    opened.current = true;
  }, [phase]);

  const run = async (request) => {
    if (busy.current) return;
    busy.current = true;
    try {
      await request();
    } catch (e) {
      onError(errorMessage(e));
    } finally {
      busy.current = false;
    }
  };
  const start = (name, seconds) =>
    run(async () => {
      await api.startFocus(name, seconds, state.sound);
      onDraft({ title: "", minutes: null });
    });
  const actions = {
    onStart: start,
    onPause: () => run(api.pauseFocus),
    onResume: () => run(api.resumeFocus),
    onEnd: () => run(api.endFocus),
    onSound: (on) => run(() => api.setFocusSound(on)),
  };

  const onKeyDown = (e) => {
    // a key held down since Focus was opened must not also start or stop it
    if (e.repeat && (e.key === "Enter" || (e.key === " " && e.target.tagName !== "INPUT"))) {
      e.preventDefault();
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.target !== box.current) return;
    if (e.key === " " && (phase === "running" || phase === "paused")) {
      e.preventDefault();
      if (phase === "running") actions.onPause();
      else actions.onResume();
    } else if (e.key === "Enter" && phase === "done") {
      e.preventDefault();
      actions.onEnd();
    } else if (e.key.length === 1 && e.key !== " " && !e.ctrlKey && !e.altKey && !e.metaKey) {
      // not prevented: the key goes on to the search field
      onType();
    }
  };

  const onMouseDown = (e) => {
    if (e.target.closest("input")) return;
    // a press on a button leaves the keyboard where it is in the section
    e.preventDefault();
    if (!box.current.contains(document.activeElement)) takeKeyboard();
  };

  const [cap, hint] = HINTS[phase];
  return (
    <motion.section
      ref={box}
      tabIndex={-1}
      aria-label="Focus"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.1 }}
      onKeyDown={onKeyDown}
      onMouseDown={onMouseDown}
      style={COLOR}
      className="flex flex-col gap-3 border-t border-separator pt-3 pb-2 outline-none"
    >
      <div className="flex h-6 shrink-0 items-center gap-2 pr-5 pl-[14px]">
        <ResultIcon icon={{ type: "inbuilt", name: "focus" }} size={20} />
        <span className="flex-1 text-[13px] font-medium text-label">Focus</span>
        <kbd className="rounded-[3px] bg-fill-strong px-1.5 py-px font-sans text-[10px] font-medium text-label">{cap}</kbd>
        <span className="-ml-0.5 text-[11px] text-secondary">{hint}</span>
      </div>
      {state.session ? (
        <CurrentSession state={state} {...actions} />
      ) : (
        <NewSession state={state} draft={draft} onDraft={onDraft} titleRef={title} {...actions} />
      )}
    </motion.section>
  );
});
