// The little Markdown an answer uses, as data: it is drawn as elements, never as HTML.

/**
 * `**bold**`, `*italic*` and `` `code` `` of one line, as `[{ text, bold?, italic?, code? }]`; links become their text.
 * A star or underscore is italic only around words, so that `2 * 3 * 4` and `snake_case_name` stay as they are.
 */
export function inline(line) {
  const parts = [];
  const pattern =
    /\*\*(.+?)\*\*|__(.+?)__|`([^`]+)`|\[([^\]]+)\]\([^)]*\)|(?<![*\w])\*(?![\s*])(.+?)(?<![\s*])\*(?![*\w])|(?<!\w)_(?![\s_])(.+?)(?<![\s_])_(?!\w)/g;
  let from = 0;
  for (const match of line.matchAll(pattern)) {
    if (match.index > from) parts.push({ text: line.slice(from, match.index) });
    const bold = match[1] ?? match[2];
    const italic = match[5] ?? match[6];
    if (bold) parts.push({ text: bold.replace(/`/g, ""), bold: true });
    else if (match[3]) parts.push({ text: match[3], code: true });
    else if (italic) parts.push({ text: italic.replace(/`/g, ""), italic: true });
    else parts.push({ text: match[4] });
    from = match.index + match[0].length;
  }
  if (from < line.length) parts.push({ text: line.slice(from) });
  return parts;
}

/**
 * The blocks of a text that may still be being written:
 * `{ type: "text" | "heading", lines }`, `{ type: "list", items: [{ mark, text, depth }] }`
 * and `{ type: "code", text }`.
 */
export function blocks(text) {
  const out = [];
  let code = null;
  for (const line of text.replace(/\r/g, "").split("\n")) {
    if (/^\s*```/.test(line)) {
      if (code) code = null;
      else out.push((code = { type: "code", text: "" }));
      continue;
    }
    if (code) {
      code.text += (code.text ? "\n" : "") + line;
      continue;
    }
    const last = out.at(-1);
    if (!line.trim()) {
      if (last) last.ended = true;
      continue;
    }
    const heading = /^\s*#{1,6}\s+(.+?)\s*#*$/.exec(line);
    const item = /^(\s*)([-*•]|\d+[.)])\s+(.+)$/.exec(line);
    if (heading) out.push({ type: "heading", lines: [heading[1]], ended: true });
    else if (item) {
      const entry = { mark: /\d/.test(item[2]) ? item[2].replace(")", ".") : "•", text: item[3], depth: item[1].length >= 2 ? 1 : 0 };
      // a blank line between items does not end their list
      if (last?.type === "list") last.items.push(entry);
      else out.push({ type: "list", items: [entry] });
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      if (last) last.ended = true;
    } else if (last?.type === "text" && !last.ended) last.lines.push(line.trim());
    else out.push({ type: "text", lines: [line.trim()] });
  }
  return out.map(({ ended: _ended, ...block }) => block);
}
