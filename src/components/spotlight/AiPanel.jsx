import { forwardRef, useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { ArrowUpRight, Check, CircleAlert, Copy, RotateCcw } from "lucide-react";
import { api } from "../../services/tauri";
import { copyText } from "../../utils/clipboard";
import { blocks, inline } from "../../utils/markdown";

/** The tallest the section gets, with its border; a longer answer scrolls. The results list makes room for it. */
export const AI_PANEL_HEIGHT = 300;
/** Border 1 + padding 24 + header 20 + gap 10. */
const ANSWER_HEIGHT = AI_PANEL_HEIGHT - 55;
const PICTURE_WIDTH = 128;
const COPIED_MS = 1200;

function Line({ text }) {
  return inline(text).map((part, i) => {
    if (part.bold) return <strong key={i} className="font-semibold">{part.text}</strong>;
    if (part.code) return <code key={i} className="rounded-[3px] bg-fill-strong px-1 font-mono text-[12px]">{part.text}</code>;
    return <span key={i}>{part.text}</span>;
  });
}

function Block({ block }) {
  if (block.type === "code") {
    return <pre className="rounded-[4px] bg-fill px-3 py-2 font-mono text-[12px] leading-[17px] break-words whitespace-pre-wrap">{block.text}</pre>;
  }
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
 * Quick AI, the section that opens below the results with Tab: the answer to
 * what was typed, as it is written. `ref` is the part that scrolls. A press
 * here must not take focus from the search field, which handles the keyboard.
 */
export const AiPanel = forwardRef(function AiPanel({ answer, onRetry }, ref) {
  const [copied, setCopied] = useState(false);
  const timer = useRef(null);
  useEffect(() => () => clearTimeout(timer.current), []);

  const openSource = () => api.openAiSource(answer.source.url).catch(() => {});

  const copy = async () => {
    try {
      await copyText(answer.text);
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), COPIED_MS);
    } catch {
      // nothing was copied, so nothing says it was
    }
  };

  return (
    <motion.section
      aria-label="Quick AI"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.1 }}
      onMouseDown={(e) => e.preventDefault()}
      className="flex flex-col gap-2.5 border-t border-separator px-[14px] py-3"
    >
      <div className="flex h-5 shrink-0 items-center gap-1.5 text-[11px] text-secondary">
        <img src="/settings-icons/ai.png" alt="" width={14} height={14} draggable={false} className="object-contain" />
        <span className="flex-1">Quick AI{answer.status === "done" && " · can make mistakes"}</span>
        {answer.source && answer.status !== "error" && <HeaderButton icon={ArrowUpRight} label="Wikipedia" onClick={openSource} />}
        {answer.status === "done" && <HeaderButton icon={copied ? Check : Copy} label={copied ? "Copied" : "Copy"} onClick={copy} />}
        {answer.status === "error" && <HeaderButton icon={RotateCcw} label="Try again" onClick={onRetry} />}
      </div>
      <div className="flex gap-4">
        <div ref={ref} aria-live="polite" style={{ maxHeight: ANSWER_HEIGHT }} className="scroll-hidden flex min-w-0 flex-1 flex-col gap-2 text-[13px] leading-[19px] text-label">
          {answer.status === "waiting" && (
            <div className="animate-pulse text-secondary">{answer.searching ? "Searching the web…" : "Thinking…"}</div>
          )}
          {blocks(answer.text).map((block, i) => (
            <Block key={i} block={block} />
          ))}
          {answer.status === "error" && (
            <div className="flex items-start gap-2 text-[12px] leading-[17px] text-danger">
              <CircleAlert size={13} className="mt-[2px] shrink-0" aria-hidden />
              <span className="min-w-0 break-words">{answer.error}</span>
            </div>
          )}
        </div>
        {answer.status !== "error" && <Picture key={answer.source?.url} source={answer.source} onOpen={openSource} />}
      </div>
    </motion.section>
  );
});
