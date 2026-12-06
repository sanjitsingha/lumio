import { forwardRef, useEffect, useImperativeHandle, useLayoutEffect, useRef } from "react";
import { domAt, parse, render, selectionOffsets, serialize } from "../../utils/richText";

/** Where the character before the caret is drawn: a "{" just typed opens the placeholders there. */
function rectBeforeCaret(box) {
  const fallback = box.getBoundingClientRect();
  try {
    const range = document.getSelection().getRangeAt(0).cloneRange();
    const { startContainer: node, startOffset: offset } = range;
    if (node.nodeType === Node.TEXT_NODE && offset > 0) range.setStart(node, offset - 1);
    const rect = range.getClientRects()[0] ?? range.getBoundingClientRect();
    return { left: rect.left, top: rect.top, bottom: rect.bottom };
  } catch {
    // no layout to ask (or no selection): the box's top left
    return { left: fallback.left, top: fallback.top, bottom: fallback.top + 19 };
  }
}

/** The formatting buttons each element stands for. */
const FORMAT_OF = { STRONG: "bold", B: "bold", EM: "italic", I: "italic", U: "underline", S: "strikethrough", STRIKE: "strikethrough", DEL: "strikethrough", A: "link" };

/** The formatting of the words at `node`: every format around it, up to `box`. */
function formatsAt(box, node) {
  const found = new Set();
  for (let at = node; at && at !== box; at = at.parentNode) {
    if (FORMAT_OF[at.nodeName]) found.add(FORMAT_OF[at.nodeName]);
  }
  return found;
}

/** The formatting the whole selection has: what is around both of its ends. */
function selectionFormats(box) {
  const selection = document.getSelection();
  if (!selection?.rangeCount) return new Set();
  const range = selection.getRangeAt(0);
  const start = formatsAt(box, range.startContainer);
  const end = formatsAt(box, range.endContainer);
  return new Set([...start].filter((f) => end.has(f)));
}

/**
 * A text box that shows Markdown as it looks: **bold** in bold, a link as a
 * link. `value` and `onChange(markdown, { caret, charRect })` are the
 * Markdown, as a textarea's would be its text. `ref` gives `focus`,
 * `selection()` (Markdown offsets), `setValue(markdown, [start, end])` and
 * `selectionRect()`. `onCaret(start, end, formats)` hears the selection move,
 * with the formatting it is in (`bold`, `italic`, … as a Set).
 */
export const RichText = forwardRef(function RichText({ value, onChange, onCaret, onKeyDown, onBlur, className, ...rest }, ref) {
  const box = useRef(null);
  const points = useRef([]);
  // the Markdown the box shows now
  const shown = useRef(null);

  const draw = (md) => {
    points.current = render(box.current, md);
    shown.current = md;
  };
  useLayoutEffect(() => {
    if (value !== shown.current) draw(value);
  }, [value]);

  const select = (start, end) => {
    const range = document.createRange();
    range.setStart(...domAt(box.current, points.current, start));
    range.setEnd(...domAt(box.current, points.current, end));
    const selection = document.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
  };
  const offsets = () => selectionOffsets(box.current) ?? [shown.current.length, shown.current.length];
  const setValue = (md, [start, end]) => {
    draw(md);
    box.current.focus();
    select(start, end);
  };

  useImperativeHandle(ref, () => ({
    focus: () => box.current.focus(),
    selection: offsets,
    setValue,
    selectionRect: () => {
      try {
        return document.getSelection().getRangeAt(0).getBoundingClientRect();
      } catch {
        // no layout to ask (or no selection): the box itself
        return box.current.getBoundingClientRect();
      }
    },
  }));

  // the selection moves with the keys and the mouse, not only with typing
  useEffect(() => {
    const onSelection = () => {
      const at = selectionOffsets(box.current);
      if (at) onCaret?.(...at, selectionFormats(box.current));
    };
    document.addEventListener("selectionchange", onSelection);
    return () => document.removeEventListener("selectionchange", onSelection);
  }, [onCaret]);

  // text put in by Lummo, not by the browser, which would bring its own styles
  const replaceSelection = (text) => {
    const [start, end] = offsets();
    const md = shown.current.slice(0, start) + text + shown.current.slice(end);
    const caret = start + text.length;
    setValue(md, [caret, caret]);
    onChange(md, { caret, charRect: null });
  };

  return (
    <div
      ref={box}
      role="textbox"
      aria-multiline="true"
      contentEditable
      suppressContentEditableWarning
      spellCheck={false}
      onInput={() => {
        const md = serialize(box.current).text;
        shown.current = md;
        const caret = selectionOffsets(box.current)?.[1] ?? md.length;
        onChange(md, { caret, charRect: rectBeforeCaret(box.current) });
      }}
      onKeyDown={(e) => {
        onKeyDown?.(e);
        if (e.defaultPrevented) return;
        if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !e.altKey) {
          e.preventDefault();
          replaceSelection("\n");
        }
      }}
      onPaste={(e) => {
        e.preventDefault();
        replaceSelection(e.clipboardData.getData("text/plain").replace(/\r\n?/g, "\n"));
      }}
      onDrop={(e) => e.preventDefault()}
      onBlur={onBlur}
      className={className}
      {...rest}
    />
  );
});

/** The pieces `parse` made, as elements. */
function pieces(list) {
  return list.map((piece, i) => {
    if (piece.text !== undefined) return piece.text;
    if (piece.br) return "\n";
    // a link is shown, not followed
    if (piece.href !== undefined)
      return (
        <a key={i} title={piece.href}>
          {pieces(piece.children)}
        </a>
      );
    const Tag = piece.tag.toLowerCase();
    return <Tag key={i}>{pieces(piece.children)}</Tag>;
  });
}

/** Markdown shown as it looks, like the Text box shows it; its parent gives `lm-rich-text` and `whitespace-pre-wrap`. */
export function Formatted({ text }) {
  return <>{pieces(parse(text.replace(/\r\n?/g, "\n")))}</>;
}
