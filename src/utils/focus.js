// Focus, the timer inside Spotlight: its times, as they are chosen and shown.

/** The lengths offered, in minutes. */
export const PRESETS = [5, 15, 25, 45, 60];
export const MAX_MINUTES = 600;
/** As long as the backend keeps it (`MAX_TITLE_CHARS`). */
export const MAX_TITLE = 80;
/** What ↑ and ↓ add and take away, in minutes. */
const STEP = 5;

const inRange = (minutes) => Math.min(MAX_MINUTES, Math.max(1, minutes));

/** The minutes the form starts with, from the length last used. */
export const minutesOf = (seconds) => inRange(Math.round(seconds / 60));

/** The minutes typed into the box; null while that is no time at all. */
export function parseMinutes(text) {
  const minutes = /^\d+$/.test(text.trim()) ? Number(text) : 0;
  return minutes > 0 ? inRange(minutes) : null;
}

/** One step up or down, to the next round time: 27 → 30 or 25. */
export function stepMinutes(minutes, direction) {
  const steps = minutes / STEP;
  return inRange((direction > 0 ? Math.floor(steps) + 1 : Math.ceil(steps) - 1) * STEP);
}

/** "5 min", "1 hour" */
export const presetName = (minutes) => (minutes === 60 ? "1 hour" : `${minutes} min`);

/** What is left, up to the second that has begun: "25:00", "1:00:00" */
export function clock(ms) {
  const seconds = Math.ceil(Math.max(0, ms) / 1000);
  const two = (n) => String(n).padStart(2, "0");
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  return hours ? `${hours}:${two(minutes)}:${two(seconds % 60)}` : `${minutes}:${two(seconds % 60)}`;
}

/** "25 minutes", "1 hour 30 minutes" */
export function lengthName(seconds) {
  return [
    [Math.floor(seconds / 3600), "hour"],
    [Math.floor((seconds % 3600) / 60), "minute"],
    [seconds % 60, "second"],
  ]
    .filter(([n]) => n > 0)
    .map(([n, unit]) => `${n} ${unit}${n === 1 ? "" : "s"}`)
    .join(" ");
}

const timeOfDay = (ms) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

/** "25 minutes · Ends at 3:45 PM" */
export function sessionDetails({ seconds, phase }) {
  const state = { running: () => `Ends at ${timeOfDay(phase.endsAt)}`, paused: () => "Paused", done: () => `Ended at ${timeOfDay(phase.at)}` }[phase.state]();
  return `${lengthName(seconds)} · ${state}`;
}

/** What is left of a session, in milliseconds. */
export function timeLeft(phase, now) {
  if (phase.state === "running") return Math.max(0, phase.endsAt - now);
  return phase.state === "paused" ? phase.left : 0;
}
