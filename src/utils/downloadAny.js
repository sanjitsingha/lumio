// What the Download Any page says: sizes, lengths and how each download is going.

/** "245 MB", "1.2 GB", "800 KB"; null when the size is not known. */
export function sizeName(bytes) {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) return null;
  if (bytes < 1000 * 1000) return `${Math.max(1, Math.round(bytes / 1000))} KB`;
  if (bytes < 1000 * 1000 * 1000) {
    const mb = bytes / (1000 * 1000);
    return `${mb < 10 ? mb.toFixed(1) : Math.round(mb)} MB`;
  }
  return `${(bytes / (1000 * 1000 * 1000)).toFixed(1)} GB`;
}

/** "3:32", "1:02:05". */
export function durationName(seconds) {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return null;
  const s = Math.round(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const pad = (n) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

/** About how large a choice's file will be: "245 MB"; null when not known (a thumbnail). */
export function choiceSize(choice) {
  return sizeName(choice.size);
}

/**
 * A file's name cut to `max` characters with "…", keeping its end, which
 * tells downloads of one video apart: "A long title… (1080p).mp4".
 */
export function shortName(name, max = 40) {
  const chars = [...name];
  if (chars.length <= max) return name;
  const tail = name.match(/( \([^()]*\))?\.[a-z0-9]+$/i)?.[0] ?? "";
  const keep = Math.max(1, max - [...tail].length - 1);
  return `${chars.slice(0, keep).join("").trimEnd()}…${tail}`;
}

/** "1 min left", "40 s left". */
function leftName(eta) {
  if (eta == null) return null;
  if (eta < 60) return `${eta} s left`;
  if (eta < 3600) return `${Math.ceil(eta / 60)} min left`;
  return `${Math.floor(eta / 3600)} h ${Math.ceil((eta % 3600) / 60)} min left`;
}

/** The line under a download: "45% · 2.1 MB/s · 1 min left", "Merging…", "Saved in Downloads". */
export function jobLine(job) {
  switch (job.state) {
    case "done":
      return job.folder ? `Saved in ${job.folder}` : "Saved";
    case "failed":
      return job.error || "The download failed.";
    case "cancelled":
      return "Stopped";
    default: {
      if (job.stage !== "Downloading") return `${job.stage}…`;
      const parts = [];
      if (job.progress != null) parts.push(`${Math.floor(job.progress * 100)}%`);
      const speed = sizeName(job.speed);
      if (speed) parts.push(`${speed}/s`);
      const left = leftName(job.eta);
      if (left) parts.push(left);
      return parts.length ? parts.join(" · ") : "Downloading…";
    }
  }
}

/** How far setting up is: "Downloading FFmpeg (3 of 3) · 34 of 93 MB". */
export function setupLine(setup) {
  if (setup.state !== "running") return null;
  if (!setup.tool) return "Starting…";
  const of = `${setup.step} of ${setup.steps}`;
  const done = sizeName(setup.done);
  const amount = setup.total ? `${done} of ${sizeName(setup.total)}` : done;
  return `Downloading ${setup.tool} (${of})${amount ? ` · ${amount}` : ""}`;
}

/** Of the tools to download: "about 160 MB". */
export function setupSize(missing) {
  const mb = missing.reduce((sum, tool) => sum + tool.megabytes, 0);
  return `about ${mb} MB`;
}

/** Whether pasted text is a YouTube link, to look it up at once. */
export function looksLikeYouTube(text) {
  return /^\s*(https?:\/\/)?((www|m|music)\.)?(youtube\.com|youtu\.be|youtube-nocookie\.com)\/\S+\s*$/i.test(text);
}

/** The video's choices by kind, in the order the page shows them. */
export function choiceGroups(video) {
  const of = (kind) => video.choices.filter((c) => c.kind === kind);
  return [
    { kind: "video", title: "Video", choices: of("video") },
    { kind: "audio", title: "Audio", choices: of("audio") },
    { kind: "thumbnail", title: "Thumbnail", choices: of("thumbnail") },
  ].filter((group) => group.choices.length > 0);
}
