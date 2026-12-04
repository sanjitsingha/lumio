import { describe, expect, it } from "vitest";
import { choiceGroups, choiceSize, shortName, durationName, jobLine, looksLikeYouTube, setupLine, setupSize, sizeName } from "../src/utils/downloadAny";

describe("Download Any", () => {
  it("names sizes and lengths", () => {
    expect([800, 450_000, 5_240_000, 245_400_000, 1_230_000_000].map(sizeName)).toEqual(["1 KB", "450 KB", "5.2 MB", "245 MB", "1.2 GB"]);
    expect(sizeName(null)).toBeNull();
    expect([5, 212, 3725].map(durationName)).toEqual(["0:05", "3:32", "1:02:05"]);
    expect(durationName(undefined)).toBeNull();
    expect(choiceSize({ label: "1080p60", size: 53_400_000 })).toBe("53 MB");
    expect(choiceSize({ label: "1280×720", size: null })).toBeNull();
  });

  it("says how a download is going", () => {
    const running = { state: "running", stage: "Downloading", progress: 0.456, speed: 2_100_000, eta: 75 };
    expect(jobLine(running)).toBe("45% · 2.1 MB/s · 2 min left");
    expect(jobLine({ ...running, progress: null, speed: null, eta: 30 })).toBe("30 s left");
    expect(jobLine({ ...running, progress: null, speed: null, eta: null })).toBe("Downloading…");
    expect(jobLine({ state: "running", stage: "Merging" })).toBe("Merging…");
    expect(jobLine({ state: "done", folder: "Downloads" })).toBe("Saved in Downloads");
    expect(jobLine({ state: "done", folder: "YouTube" })).toBe("Saved in YouTube");
    expect(jobLine({ state: "done" })).toBe("Saved");
    expect(jobLine({ state: "failed", error: "This video is private." })).toBe("This video is private.");
    expect(jobLine({ state: "cancelled" })).toBe("Stopped");
  });

  it("says how setting up is going", () => {
    const missing = [
      { name: "yt-dlp", megabytes: 24 },
      { name: "QuickJS", megabytes: 2 },
      { name: "FFmpeg", megabytes: 93 },
    ];
    expect(setupSize(missing)).toBe("about 119 MB");
    expect(setupLine({ state: "idle" })).toBeNull();
    expect(setupLine({ state: "running", tool: "", step: 0, steps: 0, done: 0, total: null })).toBe("Starting…");
    expect(setupLine({ state: "running", tool: "FFmpeg", step: 3, steps: 3, done: 34_000_000, total: 92_600_000 })).toBe(
      "Downloading FFmpeg (3 of 3) · 34 MB of 93 MB",
    );
  });

  it("shortens long file names, keeping their end", () => {
    const long = "Hijr (ہجر) - Agar Ijazat Ho - Soulful Urdu Ghazal (Jaun Elia) - Ramz (1080p).mp4";
    const short = shortName(long);
    expect(short).toBe("Hijr (ہجر) - Agar Ijazat Ho… (1080p).mp4");
    expect([...short].length).toBeLessThanOrEqual(40);
    expect(shortName("Short title (720p).mp4")).toBe("Short title (720p).mp4");
    expect(shortName("A".repeat(60) + ".mp3")).toBe("A".repeat(35) + "….mp3");
  });

  it("knows a YouTube link when one is pasted", () => {
    for (const link of ["https://www.youtube.com/watch?v=dQw4w9WgXcQ", "youtu.be/dQw4w9WgXcQ", " https://m.youtube.com/shorts/abc "]) {
      expect(looksLikeYouTube(link), link).toBe(true);
    }
    for (const text of ["hello", "https://vimeo.com/1", "https://youtube.com.evil.example/x", "youtube.com"]) {
      expect(looksLikeYouTube(text), text).toBe(false);
    }
  });

  it("groups a video's choices", () => {
    const video = {
      choices: [
        { id: "video-1080p", kind: "video" },
        { id: "thumbnail", kind: "thumbnail" },
        { id: "video-720p", kind: "video" },
      ],
    };
    expect(choiceGroups(video).map((g) => [g.title, g.choices.map((c) => c.id)])).toEqual([
      ["Video", ["video-1080p", "video-720p"]],
      ["Thumbnail", ["thumbnail"]],
    ]);
  });
});
