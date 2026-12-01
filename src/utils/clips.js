// How Quick files names a copy or a screenshot.

const KINDS = { text: "Text", link: "Link", image: "Image", video: "Video", file: "File" };

/** "https://www.example.com/a/b?c" → "example.com/a/b?c" */
export function linkTitle(link) {
  try {
    const url = new URL(link.trim());
    return (url.host.replace(/^www\./, "") + url.pathname + url.search).replace(/\/$/, "");
  } catch {
    return link.trim();
  }
}

/** One line for the list. */
export function clipTitle(item) {
  if (item.kind === "link") return linkTitle(item.text);
  if (item.kind === "text") return item.text.replace(/\s+/g, " ").trim().slice(0, 160) || "Blank text";
  const name = item.name ?? "Copied image";
  return item.count > 1 ? `${name} and ${item.count - 1} more` : name;
}

export function kindName(item) {
  if (item.count > 1) return `${item.count} files`;
  return KINDS[item.kind] ?? "File";
}

/** "now", "5m", "3h", "2d" */
export function timeAgo(at, now = Date.now()) {
  const minutes = Math.floor(Math.max(0, now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}h`;
  return `${Math.floor(minutes / (24 * 60))}d`;
}

/** What the preview adds: a text's length, and when it was copied. */
export function details(item, now = Date.now()) {
  const date = new Date(item.at);
  const today = new Date(now).toDateString() === date.toDateString();
  const time = date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const when = today ? `Today, ${time}` : `${date.toLocaleDateString([], { day: "numeric", month: "short" })}, ${time}`;
  if (item.kind !== "text") return when;
  const length = item.length ?? item.text.length;
  return `${length.toLocaleString()} ${length === 1 ? "character" : "characters"} · ${when}`;
}
