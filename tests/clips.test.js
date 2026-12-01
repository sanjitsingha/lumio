import { describe, expect, it } from "vitest";
import { clipTitle, details, kindName, linkTitle, timeAgo } from "../src/utils/clips";

describe("Quick files names", () => {
  it("gives each copy one line", () => {
    expect(clipTitle({ kind: "text", text: "  two\n\tlines  ", count: 1 })).toBe("two lines");
    expect(clipTitle({ kind: "text", text: " \n ", count: 1 })).toBe("Blank text");
    expect(clipTitle({ kind: "link", text: "https://www.lummo.space/docs/", count: 1 })).toBe("lummo.space/docs");
    expect(clipTitle({ kind: "image", name: null, count: 1 })).toBe("Copied image");
    expect(clipTitle({ kind: "file", name: "a.pdf", count: 3 })).toBe("a.pdf and 2 more");
    expect(linkTitle("not a link")).toBe("not a link");
  });

  it("says what it is and how old", () => {
    expect(kindName({ kind: "video", count: 1 })).toBe("Video");
    expect(kindName({ kind: "file", count: 4 })).toBe("4 files");
    const now = 1_800_000_000_000;
    expect([0, 59_000, 60_000, 3_600_000, 86_400_000 * 2].map((ms) => timeAgo(now - ms, now))).toEqual(["now", "now", "1m", "1h", "2d"]);
    expect(timeAgo(now + 5000, now)).toBe("now");
    expect(details({ kind: "text", text: "abc", length: 1234, at: now }, now)).toMatch(/^1.?234 characters · Today, /);
    expect(details({ kind: "image", at: now - 86_400_000 * 40 }, now)).not.toMatch(/Today|character/);
  });
});
