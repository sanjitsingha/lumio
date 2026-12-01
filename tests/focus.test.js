import { describe, expect, it } from "vitest";
import { clock, lengthName, minutesOf, parseMinutes, presetName, sessionDetails, stepMinutes, timeLeft } from "../src/utils/focus";

const MINUTE = 60_000;

describe("focus times", () => {
  it("reads typed minutes", () => {
    for (const [text, minutes] of [["25", 25], [" 7 ", 7], ["0", null], ["", null], ["abc", null], ["2.5", null], ["-5", null], ["999", 600]]) {
      expect(parseMinutes(text), text).toBe(minutes);
    }
  });

  it("steps to round times", () => {
    for (const [from, direction, to] of [[25, 1, 30], [27, 1, 30], [27, -1, 25], [25, -1, 20], [5, -1, 1], [1, 1, 5], [1, -1, 1], [600, 1, 600]]) {
      expect(stepMinutes(from, direction), `${from} ${direction}`).toBe(to);
    }
  });

  it("starts with the length last used", () => {
    expect([1500, 6, 3600, 99_999].map(minutesOf)).toEqual([25, 1, 60, 600]);
  });

  it("shows what is left", () => {
    for (const [ms, text] of [[25 * MINUTE, "25:00"], [24 * MINUTE + 59_001, "25:00"], [24 * MINUTE + 59_000, "24:59"], [59_000, "0:59"], [1, "0:01"], [0, "0:00"], [-5, "0:00"], [60 * MINUTE, "1:00:00"], [600 * MINUTE, "10:00:00"]]) {
      expect(clock(ms), String(ms)).toBe(text);
    }
    expect(timeLeft({ state: "running", endsAt: 5000 }, 2000)).toBe(3000);
    expect(timeLeft({ state: "running", endsAt: 5000 }, 9000)).toBe(0);
    expect(timeLeft({ state: "paused", left: 700 }, 9000)).toBe(700);
    expect(timeLeft({ state: "done", at: 5000 }, 9000)).toBe(0);
  });

  it("names lengths", () => {
    expect([60, 1500, 3600, 5400, 7200, 6].map(lengthName)).toEqual(["1 minute", "25 minutes", "1 hour", "1 hour 30 minutes", "2 hours", "6 seconds"]);
    expect([5, 45, 60].map(presetName)).toEqual(["5 min", "45 min", "1 hour"]);
  });

  it("says how a session is", () => {
    const at = new Date(2026, 11, 2, 15, 45).getTime();
    const time = new Date(at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
    const details = (phase) => sessionDetails({ seconds: 1500, phase });
    expect(details({ state: "running", endsAt: at })).toBe(`25 minutes · Ends at ${time}`);
    expect(details({ state: "done", at })).toBe(`25 minutes · Ended at ${time}`);
    expect(details({ state: "paused", left: 5 })).toBe("25 minutes · Paused");
  });
});
