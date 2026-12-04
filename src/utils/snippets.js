// Super Snippet's helpers that need no window: finding and ordering snippets,
// the editor's form, placeholders put in at the cursor, and what is said of an import.

/** The longest a snippet's text can be, in characters (as the backend counts them). */
export const MAX_TEXT = 65_536;

/** Lowercase and without accents, so "Cafe" finds "Café". */
const fold = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();

/** Each snippet's folded fields, worked out once per version of it. */
const folded = new WeakMap();
function foldedOf(snippet) {
  let f = folded.get(snippet);
  if (!f) {
    const name = fold(snippet.name);
    f = {
      name,
      words: name.split(/[^\p{L}\p{N}]+/u).filter(Boolean),
      keyword: snippet.keyword ? fold(snippet.keyword) : "",
      tags: (snippet.tags ?? []).map(fold),
      text: fold(snippet.text),
    };
    folded.set(snippet, f);
  }
  return f;
}

/** Whether `word`'s letters come in `name` in order, like "hadr" in "hospital address". */
function inOrder(name, word) {
  let at = 0;
  for (const c of word) {
    at = name.indexOf(c, at);
    if (at < 0) return false;
    at += c.length;
  }
  return true;
}

/**
 * How well one word of a search matches a snippet; 0 for not at all. Its
 * keyword counts most, then its name (all of it, its start, a word in it, anywhere),
 * then its tags, then its text, and last the name's letters in order.
 */
function wordScore(word, snippet) {
  const f = foldedOf(snippet);
  let score = 0;
  const better = (s) => {
    score = Math.max(score, s);
  };
  if (f.keyword === word) better(120);
  else if (f.keyword.startsWith(word)) better(90);
  else if (f.keyword.includes(word)) better(45);
  if (f.name === word) better(110);
  else if (f.name.startsWith(word)) better(100);
  else if (f.words.some((w) => w.startsWith(word))) better(80);
  else if (f.name.includes(word)) better(60);
  if (f.tags.some((t) => t.startsWith(word))) better(50);
  if (score === 0 && f.text.includes(word)) better(30);
  if (score === 0 && inOrder(f.name, word)) better(15);
  return score;
}

/** Pinned first, then the better match, then the more used, the more lately used, and by name. */
function compare(a, b) {
  return (
    Number(b.snippet.pinned) - Number(a.snippet.pinned) ||
    b.score - a.score ||
    (b.snippet.useCount ?? 0) - (a.snippet.useCount ?? 0) ||
    (b.snippet.lastUsedAt ?? 0) - (a.snippet.lastUsedAt ?? 0) ||
    a.snippet.name.localeCompare(b.snippet.name)
  );
}

/**
 * The snippets that match a search, best first. Every word of it must match
 * the name, keyword, tags or text; `tag` keeps only the snippets with that tag.
 */
export function searchSnippets(snippets, query = "", tag = null) {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const wanted = tag ? fold(tag) : null;
  const found = [];
  for (const snippet of snippets) {
    if (wanted && !foldedOf(snippet).tags.includes(wanted)) continue;
    let score = 0;
    for (const word of words) {
      const s = wordScore(word, snippet);
      if (s === 0) {
        score = -1;
        break;
      }
      score += s;
    }
    if (score >= 0) found.push({ snippet, score });
  }
  return found.sort(compare).map((f) => f.snippet);
}

/** Every tag in use, each once, in order. */
export function allTags(snippets) {
  const seen = new Map();
  for (const tag of snippets.flatMap((s) => s.tags ?? [])) {
    if (!seen.has(fold(tag))) seen.set(fold(tag), tag);
  }
  return [...seen.values()].sort((a, b) => a.localeCompare(b));
}

/** The first line of a snippet's text with something on it, for its row. */
export function firstLine(text, max = 140) {
  const line = text.split(/\r?\n/).find((l) => l.trim()) ?? "";
  const trimmed = line.trim();
  return trimmed.length > max ? `${trimmed.slice(0, max - 1)}…` : trimmed;
}

/** Characters, as the backend counts them: an emoji is one. */
export const characterCount = (text) => [...text].length;

/** "1 snippet", "12 snippets". */
export const snippetCount = (n) => `${n.toLocaleString("en-US")} ${n === 1 ? "snippet" : "snippets"}`;

// ---- the editor's form ------------------------------------------------------

/** What the editor shows of a snippet (or a new one): tags as one line, "a, b". */
export function formOf(snippet) {
  return {
    name: snippet?.name ?? "",
    keyword: snippet?.keyword ?? "",
    tags: (snippet?.tags ?? []).join(", "),
    text: snippet?.text ?? "",
  };
}

/** What is sent to be checked and saved. */
export function draftOf(form, id = null) {
  return {
    id,
    name: form.name,
    text: form.text,
    keyword: form.keyword.trim() || null,
    tags: form.tags
      .split(",")
      .map((t) => t.trim())
      .filter(Boolean),
  };
}

/** Whether the form says something other than `snippet` (or a new, empty one) does. */
export function isChanged(form, snippet) {
  const saved = formOf(snippet);
  return Object.keys(saved).some((k) => (k === "tags" ? draftOf(form).tags.join() !== draftOf(saved).tags.join() : form[k] !== saved[k]));
}

/** The errors and warnings the check found for one field. */
export function problemsOf(check, field) {
  return {
    errors: (check?.errors ?? []).filter((p) => p.field === field).map((p) => p.message),
    warnings: (check?.warnings ?? []).filter((p) => p.field === field).map((p) => p.message),
  };
}

// ---- placeholders ------------------------------------------------------------

/** The editor's "Insert Placeholder" menu. */
export const PLACEHOLDERS = [
  { label: "Date", insert: "{date}" },
  { label: "Time", insert: "{time}" },
  { label: "Date and Time", insert: "{datetime}" },
  { label: "Day", insert: "{day}" },
  { label: "Clipboard", insert: "{clipboard}" },
  { label: "Cursor", insert: "{cursor}" },
  { label: "Argument", insert: '{argument name="name"}' },
  { label: "Snippet", insert: '{snippet name="Name"}' },
  { label: "UUID", insert: "{uuid}" },
  { label: "Calculator", insert: '{calculator expression="1500*0.18"}' },
];

/**
 * `insert` put in `text` in place of the selection from `start` to `end`. What
 * is selected after it is its first value in quotes, ready to be typed over,
 * or nothing, with the caret after it.
 */
export function insertPlaceholder(text, start, end, insert) {
  const next = text.slice(0, start) + insert + text.slice(end);
  const quoted = insert.match(/"([^"]*)"/);
  if (quoted) {
    const from = start + quoted.index + 1;
    return { text: next, selection: [from, from + quoted[1].length] };
  }
  return { text: next, selection: [start + insert.length, start + insert.length] };
}

/**
 * The rendered text split where `{cursor}` puts the caret, `fromEnd`
 * characters before its end, a line break (`\r\n`) counting as one; the
 * caret is at the end when there is no `{cursor}`.
 */
export function splitAtCursor(text, fromEnd) {
  if (fromEnd == null) return [text, ""];
  let at = text.length;
  for (let left = fromEnd; left > 0 && at > 0; left--) {
    const pair = text.slice(at - 2, at);
    const surrogates = /[\uD800-\uDBFF][\uDC00-\uDFFF]/.test(pair);
    at -= pair === "\r\n" || surrogates ? 2 : 1;
  }
  return [text.slice(0, at), text.slice(at)];
}

/** The values first given to a snippet's arguments: their defaults, or a dropdown's first choice. */
export function startingValues(fields, typed = {}) {
  return Object.fromEntries(fields.map((f) => [f.key, typed[f.key] ?? f.default ?? f.options[0] ?? ""]));
}

// ---- import -------------------------------------------------------------------

/** What is said of an import, a sentence a line. */
export function importLines({ imported, skipped, invalid, keywordDropped }) {
  const lines = [];
  if (imported > 0) lines.push(`Imported ${snippetCount(imported)}.`);
  else lines.push(skipped > 0 ? "Nothing new: every snippet in the file is here already." : "There were no snippets in the file to import.");
  if (imported > 0 && skipped > 0) lines.push(`${snippetCount(skipped)} ${skipped === 1 ? "was" : "were"} here already.`);
  if (invalid > 0) lines.push(`${snippetCount(invalid)} could not be read: ${invalid === 1 ? "it has" : "they have"} no name or text, or too much text.`);
  if (keywordDropped.length > 0) {
    lines.push(`Imported without a keyword, as another snippet has it or it cannot be one: ${keywordDropped.join(", ")}.`);
  }
  return lines;
}
