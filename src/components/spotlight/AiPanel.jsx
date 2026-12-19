import { forwardRef, useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { motion } from "framer-motion";
import { ArrowUpRight, Check, CircleAlert, Copy, RotateCcw } from "lucide-react";
import { isWriting } from "../../hooks/useQuickAi";
import { api } from "../../services/tauri";
import { copyText } from "../../utils/clipboard";
import { blocks, inline } from "../../utils/markdown";
import { placeTip } from "../../utils/tip";

/** The tallest the section gets, with its border; a longer answer scrolls. The results list makes room for it. */
export const AI_PANEL_HEIGHT = 300;
/** Border 1 + padding 24 + header 20 + gap 10. */
const ANSWER_HEIGHT = AI_PANEL_HEIGHT - 55;
const PICTURE_WIDTH = 128;
const COPIED_MS = 1200;
/** As in Quick files. */
const TIP_DELAY_MS = 400;
/** Keys that only change another key; they stay with the selected text. */
const MODIFIERS = ["Control", "Meta", "Shift", "Alt", "AltGraph"];

// the values the answer shows on a shaded background (Markdown code) are `data-value`: a click copies one

function Line({ text }) {
  return inline(text).map((part, i) => {
    if (part.bold) return <strong key={i} className="font-semibold">{part.text}</strong>;
    if (part.italic) return <em key={i}>{part.text}</em>;
    if (part.code) {
      return (
        <code key={i} data-value className="cursor-pointer rounded-[3px] bg-fill-strong px-1 font-mono text-[12px] hover:bg-separator-strong">
          {part.text}
        </code>
      );
    }
    return <span key={i}>{part.text}</span>;
  });
}

function Block({ block }) {
  if (block.type === "code") {
    return (
      <pre data-value className="cursor-pointer rounded-[4px] bg-fill px-3 py-2 font-mono text-[12px] leading-[17px] break-words whitespace-pre-wrap hover:bg-fill-strong">
        {block.text}
      </pre>
    );
  }
  if (block.type === "math") return <p className="pl-3 break-words">{block.text}</p>;
  if (block.type === "list") {
    return (
      <ul className="flex flex-col gap-1">
        {block.items.map((item, i) => (
          <li key={i} className="flex gap-2" style={{ paddingLeft: item.depth * 16 }}>
            <span className="min-w-[10px] shrink-0 text-secondary">{item.mark}</span>
            <span className="min-w-0 break-words">
              <Line text={item.text} />
            </span>
          </li>
        ))}
      </ul>
    );
  }
  return (
    <p className={block.type === "heading" ? "font-semibold" : "break-words"}>
      <Line text={block.lines.join(" ")} />
    </p>
  );
}

/** The picture of the Wikipedia page about it; a click opens the page. */
function Picture({ source, onOpen }) {
  const [broken, setBroken] = useState(false);
  if (!source?.image || broken) return null;
  return (
    <button
      type="button"
      tabIndex={-1}
      title={`${source.title} on Wikipedia`}
      aria-label={`Open ${source.title} on Wikipedia`}
      onClick={onOpen}
      style={{ width: PICTURE_WIDTH }}
      // diagrams are drawn for a white page
      className="shrink-0 self-start overflow-hidden rounded-[6px] bg-white transition-opacity hover:opacity-85"
    >
      <img src={source.image} alt="" draggable={false} onError={() => setBroken(true)} style={{ maxHeight: ANSWER_HEIGHT }} className="block w-full object-cover" />
    </button>
  );
}

/** A question of the conversation, on the right as in a chat. */
function Question({ text }) {
  return (
    <div className="max-w-[85%] self-end rounded-[8px] bg-fill px-2.5 py-1 break-words whitespace-pre-wrap">{text}</div>
  );
}

/** One answer, as it is written. */
function Reply({ turn }) {
  return (
    <>
      {turn.status === "waiting" && (
        <div className="animate-pulse text-secondary">{turn.searching ? "Searching the web…" : "Thinking…"}</div>
      )}
      {blocks(turn.text).map((block, i) => (
        <Block key={i} block={block} />
      ))}
      {turn.status === "stopped" && <div className="text-[12px] text-secondary">Stopped</div>}
      {turn.status === "error" && (
        <div className="flex items-start gap-2 text-[12px] leading-[17px] text-danger">
          <CircleAlert size={13} className="mt-[2px] shrink-0" aria-hidden />
          <span className="min-w-0 break-words">{turn.error}</span>
        </div>
      )}
    </>
  );
}

function HeaderButton({ icon: Icon, label, onClick }) {
  return (
    <button
      type="button"
      tabIndex={-1}
      onClick={onClick}
      className="flex h-5 items-center gap-1 rounded-[4px] px-1.5 text-[11px] text-secondary hover:bg-fill"
    >
      <Icon size={11} aria-hidden />
      {label}
    </button>
  );
}

/**
 * Quick AI, the section that opens below the results with Tab: the
 * conversation (`chat`, from useQuickAi), its last answer as it is written.
 * Its questions are shown when `showQuestions`; otherwise the only one is
 * still in the search field. `ref` is the part that scrolls. A press here
 * must not take focus from the search field, which handles the keyboard,
 * except in the answers, whose text can be selected and copied: a key pressed
 * there goes back to the search field through `onKeyDown`.
 */
export const AiPanel = forwardRef(function AiPanel({ chat, showQuestions, onRetry, onKeyDown }, ref) {
  const [copied, setCopied] = useState(false);
  const timer = useRef(null);
  // "Click to copy" or "Copied" beside the pointer over a value, else null
  const [tip, setTip] = useState(null);
  const tipBox = useRef(null);
  const tipTimer = useRef(null);
  const section = useRef(null);
  const hovered = useRef(null);
  const scroller = useRef(null);
  const lastTurn = useRef(null);
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      clearTimeout(tipTimer.current);
    },
    [],
  );

  const setScroller = useCallback(
    (el) => {
      scroller.current = el;
      if (typeof ref === "function") ref(el);
      else if (ref) ref.current = el;
    },
    [ref],
  );

  const last = chat.at(-1);
  // a follow-up starts at the top, with room below it to be written (its turn is as tall as the view)
  const many = chat.length > 1;
  useEffect(() => {
    const box = scroller.current;
    const turn = lastTurn.current;
    if (!many || !box || !turn) return;
    const top = turn.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop;
    box.scrollTo?.({ top, behavior: "smooth" });
  }, [chat.length, many]);

  // the Wikipedia page of the conversation: a follow-up has none of its own
  const failed = chat.length === 1 && last.status === "error";
  const source = failed ? null : (chat.findLast((t) => t.source)?.source ?? null);
  const openSource = () => api.openAiSource(source.url).catch(() => {});

  // a value while it is being written may not be whole yet
  const valueAt = (el) => {
    const value = el?.closest?.("[data-value]");
    return value && !value.closest("[data-writing]") ? value : null;
  };

  const hideTip = () => {
    clearTimeout(tipTimer.current);
    tipTimer.current = null;
    hovered.current = null;
    setTip(null);
  };

  // moved by hand, as in Quick files, so that a moving pointer does not draw the answer again and again
  const onPointer = (e) => {
    const value = valueAt(e.target);
    if (value !== hovered.current) hideTip();
    if (!value) return;
    hovered.current = value;
    const box = tipBox.current;
    const room = section.current?.getBoundingClientRect();
    if (!box || !room) return;
    const { x, y } = placeTip({ x: e.clientX, y: e.clientY }, { width: box.offsetWidth, height: box.offsetHeight }, room);
    box.style.transform = `translate(${x}px, ${y}px)`;
    tipTimer.current ??= setTimeout(() => setTip((shown) => shown ?? "Click to copy"), TIP_DELAY_MS);
  };

  const copyValue = async (e) => {
    const value = valueAt(e.target);
    // a drag that selected some of it was for selecting, not copying
    if (!value || !window.getSelection()?.isCollapsed) return;
    try {
      await copyText(value.textContent);
      clearTimeout(tipTimer.current);
      setTip("Copied");
    } catch {
      // nothing was copied, so nothing says it was
    }
  };

  const onAnswerKeyDown = (e) => {
    if (MODIFIERS.includes(e.key)) return;
    const key = e.key.toLowerCase();
    if (e.ctrlKey || e.metaKey) {
      // the selected text is copied as anywhere else
      if (key === "c" || key === "insert") return;
      if (key === "a") {
        e.preventDefault();
        window.getSelection()?.selectAllChildren(e.currentTarget);
        return;
      }
    }
    onKeyDown?.(e);
  };

  const copy = async () => {
    try {
      await copyText(last.text);
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), COPIED_MS);
    } catch {
      // nothing was copied, so nothing says it was
    }
  };

  return (
    <motion.section
      ref={section}
      aria-label="Quick AI"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.1 }}
      // a press in the answer starts a selection; anywhere else the search field keeps the focus
      onMouseDown={(e) => !e.target.closest?.("[data-answer]") && e.preventDefault()}
      className="flex flex-col gap-2.5 border-t border-separator px-[14px] py-3"
    >
      <div className="flex h-5 shrink-0 items-center gap-1.5 text-[11px] text-secondary">
        <img src="/settings-icons/ai.png" alt="" width={14} height={14} draggable={false} className="object-contain" />
        <span className="flex-1">Quick AI{last.status === "done" && " · can make mistakes"}</span>
        {source && <HeaderButton icon={ArrowUpRight} label="Wikipedia" onClick={openSource} />}
        {last.status === "done" && <HeaderButton icon={copied ? Check : Copy} label={copied ? "Copied" : "Copy"} onClick={copy} />}
        {last.status === "error" && <HeaderButton icon={RotateCcw} label="Try again" onClick={onRetry} />}
      </div>
      <div className="flex gap-4">
        <div
          ref={setScroller}
          data-answer
          // focusable, so that the selection's Ctrl+C reaches it
          tabIndex={-1}
          aria-live="polite"
          onKeyDown={onAnswerKeyDown}
          onMouseMove={onPointer}
          onMouseLeave={hideTip}
          onScroll={hideTip}
          onClick={copyValue}
          style={{ maxHeight: ANSWER_HEIGHT }}
          className="selectable scroll-hidden flex min-w-0 flex-1 cursor-text flex-col gap-4 text-[13px] leading-[19px] text-label outline-none"
        >
          {chat.map((turn, i) => {
            const isLast = i === chat.length - 1;
            return (
              <div
                key={i}
                ref={isLast ? lastTurn : undefined}
                data-writing={isWriting(turn) || undefined}
                style={isLast && many ? { minHeight: ANSWER_HEIGHT } : undefined}
                className="flex shrink-0 flex-col gap-2"
              >
                {showQuestions && <Question text={turn.question} />}
                <Reply turn={turn} />
              </div>
            );
          })}
        </div>
        {source && <Picture key={source.url} source={source} onOpen={openSource} />}
      </div>
      {createPortal(
        <div
          ref={tipBox}
          role="tooltip"
          className={`pointer-events-none fixed top-0 left-0 z-50 rounded-[6px] border-[0.5px] border-separator-strong bg-raised px-2 py-[3px] text-[11px] leading-[16px] whitespace-nowrap text-label shadow-control transition-opacity duration-100 ${tip ? "opacity-100" : "opacity-0"}`}
        >
          {tip ?? "Click to copy"}
        </div>,
        document.body,
      )}
    </motion.section>
  );
});
