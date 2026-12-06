// Super Snippet's Text box shows a snippet's Markdown as what it does: bold
// as bold, a link as a link. The snippet keeps its Markdown, which this turns
// into the box's contents and back, and maps positions between the two.

/** The marks around a piece of text, the longest first so `**` is never read as two `*`. */
const MARKS = [
  { tag: "STRONG", open: "**", close: "**" },
  { tag: "S", open: "~~", close: "~~" },
  { tag: "U", open: "<u>", close: "</u>" },
  { tag: "EM", open: "*", close: "*" },
  // only between words, so that snake_case stays as it is
  { tag: "EM", open: "_", close: "_", word: true },
];
const BY_TAG = { STRONG: "**", B: "**", S: "~~", STRIKE: "~~", DEL: "~~", U: "<u>", EM: "*", I: "*" };
const CLOSE = { "**": "**", "~~": "~~", "<u>": "</u>", "*": "*", _: "_" };

const isWordChar = (c) => c !== undefined && /[\p{L}\p{N}]/u.test(c);
const isSpace = (c) => c === undefined || /\s/.test(c);

/**
 * Markdown into pieces: `{ text }`, `{ br }`, `{ tag, mark, children }` and
 * `{ href, children }` for a link. What is not a whole mark stays text.
 */
export function parse(md) {
  const out = [];
  let text = "";
  const flush = () => {
    if (text) out.push({ text });
    text = "";
  };
  let i = 0;
  outer: while (i < md.length) {
    const c = md[i];
    if (c === "\n") {
      flush();
      out.push({ br: true });
      i += 1;
      continue;
    }
    if (c === "[") {
      const middle = md.indexOf("](", i + 1);
      const end = middle < 0 ? -1 : md.indexOf(")", middle + 2);
      const label = middle < 0 ? "" : md.slice(i + 1, middle);
      const href = end < 0 ? "" : md.slice(middle + 2, end);
      if (label && href && !/[\n[\]]/.test(label) && !/\s/.test(href)) {
        flush();
        out.push({ href, children: parse(label) });
        i = end + 1;
        continue;
      }
    }
    for (const { tag, open, close, word } of MARKS) {
      if (!md.startsWith(open, i) || isSpace(md[i + open.length])) continue;
      if (open === "*" && md[i + 1] === "*") continue;
      if (word && isWordChar(md[i - 1])) continue;
      let j = md.indexOf(close, i + open.length);
      // "***" closes an italic inside the bold with its first star
      while (open === "**" && j > 0 && md[j + 2] === "*") j++;
      while (j > 0) {
        const inner = md.slice(i + open.length, j);
        const fits =
          inner &&
          !isSpace(md[j - 1]) &&
          !(word && isWordChar(md[j + close.length])) &&
          !(close === "*" && md[j + 1] === "*") &&
          !(word && inner.includes("\n"));
        if (fits) {
          flush();
          out.push({ tag, mark: open, children: parse(inner) });
          i = j + close.length;
          continue outer;
        }
        j = md.indexOf(close, j + 1);
      }
    }
    text += c;
    i += 1;
  }
  flush();
  return out;
}

/**
 * Fills `root` with `md` as it looks. Returns where each piece of text and
 * each line break starts in `md`, for putting the caret back.
 */
export function render(root, md) {
  root.replaceChildren();
  const points = [];
  let at = 0;
  const build = (pieces, parent) => {
    for (const piece of pieces) {
      if (piece.text !== undefined) {
        const node = document.createTextNode(piece.text);
        parent.append(node);
        points.push({ node, start: at });
        at += piece.text.length;
      } else if (piece.br) {
        const node = document.createElement("br");
        parent.append(node);
        points.push({ node, start: at, br: true });
        at += 1;
      } else if (piece.href !== undefined) {
        // no href: a link in the box is never followed
        const node = document.createElement("a");
        node.dataset.href = piece.href;
        parent.append(node);
        at += 1;
        build(piece.children, node);
        at += 2 + piece.href.length + 1;
      } else {
        const node = document.createElement(piece.tag.toLowerCase());
        node.dataset.mark = piece.mark;
        parent.append(node);
        at += piece.mark.length;
        build(piece.children, node);
        at += CLOSE[piece.mark].length;
      }
    }
  };
  build(parse(md), root);
  // a last, empty line needs a line break of its own to put the caret on
  if (md === "" || md.endsWith("\n")) {
    const tail = document.createElement("br");
    tail.dataset.tail = "";
    root.append(tail);
  }
  return points;
}

/**
 * The Markdown of what `root` shows, and where each of `bounds`
 * (`{ node, offset }`, as a selection's ends are) is in it.
 */
export function serialize(root, bounds = []) {
  let out = "";
  const at = bounds.map(() => null);
  const mark = (node, offset) =>
    bounds.forEach((b, i) => {
      if (at[i] === null && b.node === node && b.offset === offset) at[i] = out.length;
    });
  const walk = (node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node.data.replace(/ /g, " ");
      for (let k = 0; k <= text.length; k++) {
        mark(node, k);
        if (k < text.length) out += text[k];
      }
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const name = node.nodeName;
    if (name === "BR") {
      const onlyChild = node.parentNode === root && root.childNodes.length === 1;
      if (node.dataset.tail === undefined && !onlyChild) out += "\n";
      return;
    }
    // a block the browser made starts a line
    if ((name === "DIV" || name === "P") && node !== root && out && !out.endsWith("\n")) out += "\n";
    const open = name === "A" ? "[" : (node.dataset?.mark ?? BY_TAG[name] ?? "");
    const before = out.length;
    out += open;
    const children = [...node.childNodes];
    children.forEach((child, k) => {
      mark(node, k);
      walk(child);
    });
    mark(node, children.length);
    if (!open) return;
    if (out.length === before + open.length) {
      // nothing left inside: no marks either
      out = out.slice(0, before);
      return;
    }
    out += name === "A" ? `](${node.dataset.href ?? node.getAttribute("href") ?? ""})` : CLOSE[open];
  };
  mark(root, 0);
  walk(root);
  return { text: out, at: at.map((a) => a ?? out.length) };
}

/** Where in `root`'s Markdown the selection starts and ends; null when it is elsewhere. */
export function selectionOffsets(root) {
  const selection = root.ownerDocument.getSelection();
  if (!selection?.rangeCount) return null;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null;
  const { at } = serialize(root, [
    { node: range.startContainer, offset: range.startOffset },
    { node: range.endContainer, offset: range.endOffset },
  ]);
  return at;
}

/** The place in `root` for Markdown offset `k`, from what `render` returned. */
export function domAt(root, points, k) {
  for (const p of points) {
    if (p.br) {
      if (p.start === k) return [p.node.parentNode, [...p.node.parentNode.childNodes].indexOf(p.node)];
    } else if (p.start <= k && k <= p.start + p.node.length) {
      return [p.node, k - p.start];
    }
  }
  const next = points.find((p) => p.start >= k);
  if (next) return next.br ? [next.node.parentNode, [...next.node.parentNode.childNodes].indexOf(next.node)] : [next.node, 0];
  const tail = root.querySelector("br[data-tail]");
  return tail ? [root, [...root.childNodes].indexOf(tail)] : [root, root.childNodes.length];
}

// ---- links -----------------------------------------------------------------------

/** What is typed as a link's address, made one: "example.com" goes to https://example.com. */
export function linkAddress(typed) {
  const href = typed.trim().replace(/\s+/g, "");
  if (!href) return "";
  if (/^[a-z][a-z0-9+.-]*:/i.test(href) || href.startsWith("{") || href.startsWith("/") || href.startsWith("#")) return href;
  return `https://${href}`;
}

/** The selection without the spaces at its ends, which marks must not take in. */
export function trimSelection(text, start, end) {
  while (start < end && /\s/.test(text[start])) start++;
  while (end > start && /\s/.test(text[end - 1])) end--;
  return [start, end];
}

// ---- formatting by character ------------------------------------------------------
// The buttons work on what each character looks like, and the Markdown is
// written again from that: no marks are ever left over or doubled.

/** Each button's key in a character's formatting. */
const KEY_OF = { bold: "b", italic: "i", underline: "u", strikethrough: "s" };
const TAG_KEY = { STRONG: "b", EM: "i", U: "u", S: "s" };

/** `md` as characters, `{ ch, f: { b, i, u, s, href }, at }`, `at` being where each is in `md`. */
export function characters(md) {
  const chars = [];
  let at = 0;
  const walk = (pieces, f) => {
    for (const piece of pieces) {
      if (piece.text !== undefined) {
        for (const ch of piece.text) {
          chars.push({ ch, f, at });
          at += ch.length;
        }
      } else if (piece.br) {
        chars.push({ ch: "\n", f: {}, at });
        at += 1;
      } else if (piece.href !== undefined) {
        at += 1;
        walk(piece.children, { ...f, href: piece.href });
        at += 2 + piece.href.length + 1;
      } else {
        at += piece.mark.length;
        walk(piece.children, { ...f, [TAG_KEY[piece.tag]]: true });
        at += CLOSE[piece.mark].length;
      }
    }
  };
  walk(parse(md), {});
  return chars;
}

/** How many characters come before Markdown offset `offset`. */
const charIndex = (chars, offset) => chars.filter((c) => c.at < offset).length;

/** Outermost first: a link holds bold words, never the other way round. */
const ORDER = ["href", "b", "i", "u", "s"];

/**
 * The Markdown for `chars`, and where each character is in it: formatting
 * never crosses a line, and spaces at a formatting's ends stay outside it.
 */
export function writeCharacters(chars) {
  let md = "";
  const pos = new Array(chars.length);
  const emit = (from, to, keys) => {
    if (!keys.length) {
      for (let k = from; k < to; k++) {
        pos[k] = md.length;
        md += chars[k].ch;
      }
      return;
    }
    const [key, ...rest] = keys;
    let k = from;
    while (k < to) {
      // a line break has no formatting, so it ends a formatted run and joins a plain one
      const valueOf = (c) => (c.ch === "\n" ? null : (c.f[key] ?? null));
      const value = valueOf(chars[k]);
      let end = k + 1;
      while (end < to && valueOf(chars[end]) === value) end++;
      if (!value) {
        emit(k, end, rest);
        k = end;
        continue;
      }
      let a = k;
      let b = end;
      while (a < b && /\s/.test(chars[a].ch)) a++;
      while (b > a && /\s/.test(chars[b - 1].ch)) b--;
      emit(k, a, rest);
      if (a < b) {
        const word = (c) => c !== undefined && isWordChar(c.ch);
        const open = key === "href" ? "[" : key === "b" ? "**" : key === "u" ? "<u>" : key === "s" ? "~~" : !word(chars[a - 1]) && !word(chars[b]) ? "_" : "*";
        md += open;
        emit(a, b, rest);
        md += key === "href" ? `](${value})` : CLOSE[open];
      }
      emit(b, end, rest);
      k = end;
    }
  };
  emit(0, chars.length, ORDER);
  return { md, pos };
}

/** Where character `k` starts, or the end of the text after the last one. */
const offsetOf = (written, k) => written.pos[k] ?? written.md.length;
/** The end of a selection that ends with character `k - 1`: right after it, inside its formatting. */
const endOf = (written, k) => (k > 0 ? written.pos[k - 1] + 1 : 0);

/**
 * Bold, italic, underline or strikethrough (`id`) on the selection, or off
 * when all of it has it already. With nothing selected it is the word at the
 * caret; with no word there nothing changes (null).
 */
export function toggleFormat(md, start, end, id) {
  const key = KEY_OF[id];
  const chars = characters(md);
  let a = charIndex(chars, start);
  let b = charIndex(chars, end);
  const caret = a === b;
  if (caret) {
    while (a > 0 && isWordChar(chars[a - 1].ch)) a--;
    while (b < chars.length && isWordChar(chars[b].ch)) b++;
    if (a === b) return null;
  }
  const words = chars.slice(a, b).filter((c) => c.ch !== "\n");
  const on = !words.every((c) => c.f[key]);
  for (let k = a; k < b; k++) chars[k] = { ...chars[k], f: { ...chars[k].f, [key]: on || undefined } };
  const written = writeCharacters(chars);
  if (caret) {
    const at = charIndex(characters(md), start);
    return { text: written.md, selection: [offsetOf(written, at), offsetOf(written, at)] };
  }
  return { text: written.md, selection: [offsetOf(written, a), endOf(written, b)] };
}

/** The link at the selection (or at the caret), as characters `[a, b)` and its address. */
function linkRun(chars, a, b) {
  const at = a < chars.length && chars[a].f.href ? a : a === b && a > 0 && chars[a - 1].f.href ? a - 1 : -1;
  if (at < 0) return null;
  const href = chars[at].f.href;
  if (chars.slice(a, b).some((c) => c.f.href !== href)) return null;
  let from = at;
  let to = at + 1;
  while (from > 0 && chars[from - 1].f.href === href) from--;
  while (to < chars.length && chars[to].f.href === href) to++;
  return { from, to, href };
}

/** The address of the link at the selection or the caret, or null. */
export function linkAt(md, start, end) {
  const chars = characters(md);
  return linkRun(chars, charIndex(chars, start), charIndex(chars, end))?.href ?? null;
}

/**
 * The selected words made a link to `typed`, or the link at the selection or
 * the caret given that address, with the caret just after it, where typing
 * goes on outside it. An empty address takes the link away, leaving its
 * words selected. Null when there is nothing to make a link of.
 */
export function applyLink(md, start, end, typed) {
  const href = linkAddress(typed) || undefined;
  const chars = characters(md);
  let a = charIndex(chars, start);
  let b = charIndex(chars, end);
  const run = linkRun(chars, a, b);
  if (run) [a, b] = [run.from, run.to];
  if (a === b || (!href && !run)) return null;
  for (let k = a; k < b; k++) if (chars[k].ch !== "\n") chars[k] = { ...chars[k], f: { ...chars[k].f, href } };
  const written = writeCharacters(chars);
  if (!href) return { text: written.md, selection: [offsetOf(written, a), endOf(written, b)] };
  const after = offsetOf(written, b);
  return { text: written.md, selection: [after, after] };
}
