import { describe, expect, it } from "vitest";
import { appStatus, clockName, durationName, durationOptions, timeOptions } from "../src/utils/autoQuit";

const MIN = 60_000;
const NOW = 1_800_000_000_000;

describe("auto quit", () => {
  it("names times", () => {
    expect([1, 5, 60, 90, 120, 720].map(durationName)).toEqual(["1 minute", "5 minutes", "1 hour", "1 hour 30 minutes", "2 hours", "12 hours"]);
    expect(durationOptions(30).length).toBe(12);
    expect(durationOptions(90).map((o) => o.value)).toContain(90);
  });

  it("says how each app is", () => {
    const unused = { when: "unused" };
    expect(appStatus(unused, undefined, NOW)).toBe("Not open");
    expect(appStatus(unused, { running: true, usedAt: NOW - 5000, openedAt: NOW - 60 * MIN }, NOW)).toBe("Open · in use");
    expect(appStatus(unused, { running: true, usedAt: NOW - 12 * MIN, openedAt: NOW - 60 * MIN }, NOW)).toBe("Open · last used 12 min ago");
    expect(appStatus(unused, { running: true, usedAt: NOW - 125 * MIN, openedAt: NOW - 200 * MIN }, NOW)).toBe("Open · last used 2 h ago");
    expect(appStatus({ when: "open" }, { running: true, usedAt: NOW - MIN, openedAt: NOW - 90 * MIN }, NOW)).toBe("Open for 1 hour 30 minutes");
    expect(appStatus(unused, { running: false, quitAt: NOW }, NOW)).toMatch(/^Quit at /);
    expect(appStatus({ when: "at", at: 23 * 60 }, { running: true, usedAt: NOW, openedAt: NOW }, NOW)).toBe(`Open · quits at ${clockName(23 * 60)}`);
    expect(appStatus({ when: "away" }, { running: true, usedAt: NOW - 30 * MIN, openedAt: NOW - 60 * MIN }, NOW)).toBe("Open");
  });

  it("offers every half hour of the day", () => {
    expect(timeOptions(23 * 60).length).toBe(48);
    expect(timeOptions(23 * 60 + 15).map((o) => o.value)).toContain(23 * 60 + 15);
    expect(clockName(0)).toMatch(/12:00|0:00|00:00/);
  });
});
