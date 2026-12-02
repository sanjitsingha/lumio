// Settings → Auto Quit: the times offered, and what the page says of each app.

/** The times offered, in minutes. */
export const DURATIONS = [5, 10, 15, 30, 45, 60, 120, 180, 240, 360, 480, 720];
export const DEFAULT_RULE = { when: "unused", minutes: 30, at: 23 * 60 };
/** The backend looks every 10 s: a window used since then is in use. */
const IN_USE_MS = 15_000;

/** "45 minutes", "1 hour", "2 hours", "1 hour 30 minutes" */
export function durationName(minutes) {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  const part = (n, unit) => `${n} ${unit}${n === 1 ? "" : "s"}`;
  if (!hours) return part(rest, "minute");
  return rest ? `${part(hours, "hour")} ${part(rest, "minute")}` : part(hours, "hour");
}

export function durationOptions(current) {
  const minutes = DURATIONS.includes(current) ? DURATIONS : [...DURATIONS, current].sort((a, b) => a - b);
  return minutes.map((m) => ({ value: m, label: durationName(m) }));
}

/** "5 min ago", "2 h ago", "just now" */
function ago(ms, now) {
  const minutes = Math.floor(Math.max(0, now - ms) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  return `${Math.floor(minutes / 60)} h ago`;
}

const timeOfDay = (ms) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

/** "11:00 PM": `minutes` after midnight, as the system writes times. */
export const clockName = (minutes) => timeOfDay(new Date(2026, 0, 1, Math.floor(minutes / 60), minutes % 60).getTime());

/** Every half hour of the day, and the chosen time if it is between them. */
export function timeOptions(current) {
  const times = Array.from({ length: 48 }, (_, i) => i * 30);
  if (!times.includes(current)) times.push(current);
  return times.sort((a, b) => a - b).map((m) => ({ value: m, label: clockName(m) }));
}

/** What the page says of an app under its name. */
export function appStatus(rule, status, now = Date.now()) {
  if (!status?.running) return status?.quitAt ? `Quit at ${timeOfDay(status.quitAt)}` : "Not open";
  if (rule.when === "at") return `Open · quits at ${clockName(rule.at ?? 23 * 60)}`;
  if (now - status.usedAt < IN_USE_MS) return "Open · in use";
  if (rule.when === "away") return "Open";
  if (rule.when === "open") return `Open for ${durationName(Math.max(1, Math.floor((now - status.openedAt) / 60_000)))}`;
  return `Open · last used ${ago(status.usedAt, now)}`;
}
