import { forwardRef, useEffect, useImperativeHandle, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { motion } from "framer-motion";
import { Check, File, Film, Image as ImageIcon, Link2, Text } from "lucide-react";
import { api, errorMessage } from "../../services/tauri";
import { cx } from "../../utils/cx";
import { clipTitle, details, kindName, timeAgo } from "../../utils/clips";
import { moveSelection } from "../../utils/navigation";
import { placeTip } from "../../utils/tip";
import { Select } from "../common/controls";
import { iconUrl } from "./ResultIcon";

/** The list and the preview beside it. */
const BODY_HEIGHT = 312;
const LIST_WIDTH = 344;
/** How often the open section looks for new copies and screenshots. */
const REFRESH_MS = 1000;
/** How long "Copied" shows before Spotlight closes, handing focus back for the paste. */
const COPIED_MS = 450;
/** How long the pointer is over the list before "Click to copy" comes up. */
const TIP_DELAY_MS = 400;
/** On its way to the preview the pointer crosses rows: one is only chosen if it stays there this long. */
const CROSSING_MS = 120;
/** `kinds` are what the dropdown's choice shows; the first has none, so it shows everything. */
const FILTERS = [
  { value: "all", label: "All types", kinds: null, empty: "Copy something and it will appear here" },
  { value: "text", label: "Text", kinds: ["text", "link"], empty: "No text yet" },
  { value: "images", label: "Images", kinds: ["image"], empty: "No images yet" },
  { value: "video", label: "Video", kinds: ["video"], empty: "No videos yet" },
  { value: "files", label: "Files", kinds: ["file"], empty: "No files yet" },
];

const fromClip = (clip) => ({
  ...clip,
  key: `clip:${clip.id}`,
  src: clip.kind === "image" || clip.kind === "video" ? `${iconUrl("clip", clip.id)}?v=${clip.at}` : null,
  copy: () => api.copyClip(clip.id),
});

const fromShot = (shot) => ({
  kind: "image",
  key: `shot:${shot.name}`,
  at: shot.modified,
  name: shot.name,
  count: 1,
  src: `${iconUrl("screenshot", shot.key)}?v=${shot.modified}`,
  copy: () => api.copyScreenshot(shot.name),
});

const GLYPHS = { text: Text, link: Link2, image: ImageIcon, video: Film, file: File };

/** What a row starts with: the picture itself, or its kind's glyph. */
function RowIcon({ item }) {
  const [broken, setBroken] = useState(false);
  const Glyph = GLYPHS[item.kind] ?? File;
  return (
    <span className="flex size-7 shrink-0 items-center justify-center overflow-hidden rounded-[5px] bg-fill text-secondary">
      {item.src && !broken ? (
        <img src={item.src} alt="" draggable={false} loading="lazy" onError={() => setBroken(true)} className="block h-full w-full object-cover" />
      ) : (
        <Glyph size={15} strokeWidth={1.75} aria-hidden />
      )}
    </span>
  );
}

function Row({ item, selected, copied, rowRef, onClick }) {
  return (
    <div
      ref={rowRef}
      role="option"
      aria-selected={selected}
      data-key={item.key}
      onClick={onClick}
      className={cx("flex h-10 shrink-0 cursor-default items-center gap-2.5 rounded-[5px] px-2", selected && "bg-fill-strong")}
    >
      <RowIcon key={item.src} item={item} />
      <span className="min-w-0 flex-1 truncate text-[12.5px] text-label">{clipTitle(item)}</span>
      {copied ? (
        <span className="flex shrink-0 items-center gap-1 text-[11px] font-medium text-label">
          <Check size={12} strokeWidth={2.5} aria-hidden />
          Copied
        </span>
      ) : (
        <span className="shrink-0 text-[11px] text-tertiary">{timeAgo(item.at)}</span>
      )}
    </div>
  );
}

function TextPreview({ item }) {
  return (
    <div className="scroll-hidden min-h-0 flex-1 text-[12.5px] leading-[18px] break-words whitespace-pre-wrap text-label">
      {item.kind === "link" ? <span className="break-all">{item.text.trim()}</span> : item.text}
      {item.length > item.text.length && <span className="text-tertiary"> …</span>}
    </div>
  );
}

function FilesPreview({ item }) {
  const Glyph = GLYPHS[item.kind] ?? File;
  const names = item.names?.length ? item.names : [item.name ?? "Copied image"];
  const more = item.count - names.length;
  return (
    <div className="scroll-hidden flex min-h-0 flex-1 flex-col items-center justify-center gap-3">
      <Glyph size={44} strokeWidth={1.1} className="shrink-0 text-secondary" aria-hidden />
      <div className="flex max-w-full flex-col items-center gap-1 text-center text-[12.5px] leading-[17px] text-label">
        {names.map((name, i) => (
          <span key={i} className="max-w-full break-all">
            {name}
          </span>
        ))}
        {more > 0 && <span className="text-secondary">and {more} more</span>}
      </div>
    </div>
  );
}

/** All of a copy that fits: its picture with its name below, its text, or its files' names. */
function Preview({ item }) {
  const [broken, setBroken] = useState(false);
  const pictured = Boolean(item.src) && !broken;
  const isText = item.kind === "text" || item.kind === "link";
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-3 border-l border-separator px-4 pt-1">
      {pictured ? (
        <div className="flex min-h-0 flex-1 items-center justify-center">
          <img src={item.src} alt="" draggable={false} onError={() => setBroken(true)} className="block max-h-full max-w-full rounded-[5px] object-contain" />
        </div>
      ) : isText ? (
        <TextPreview item={item} />
      ) : (
        <FilesPreview item={item} />
      )}
      <div className="shrink-0 pb-1">
        {pictured && <div className="line-clamp-2 text-[12.5px] leading-[18px] break-words text-label">{clipTitle(item)}</div>}
        <div className="truncate text-[11px] leading-[16px] text-secondary">
          {kindName(item)} · {details(item)}
        </div>
      </div>
    </div>
  );
}

/**
 * Quick files, the section that opens below Spotlight with Tab: everything
 * copied (text, links, files, images, videos) and every screenshot, newest
 * first, as a list with a preview beside it. The dropdown narrows it to one kind.
 * A row under the pointer is previewed, and a click, or Enter, copies it again.
 * `ref` takes the keyboard (`onKeyDown` for the open dropdown, `move`,
 * `copy`) from the search field, whose focus a press here must not take.
 */
export const QuickPanel = forwardRef(function QuickPanel({ onError }, ref) {
  const [items, setItems] = useState(null);
  const [filter, setFilter] = useState(FILTERS[0]);
  const [copied, setCopied] = useState(null);
  const [chosen, setChosen] = useState(null);
  const [tip, setTip] = useState(false);
  const tipBox = useRef(null);
  const tipTimer = useRef(null);
  // where the pointer is while it is over the list
  const pointer = useRef(null);
  const crossing = useRef(null);
  // the keyboard chose last: what it scrolls under a resting pointer is not chosen
  const byKeys = useRef(false);
  const section = useRef(null);
  const filterMenu = useRef(null);
  const list = useRef(null);
  const rows = useRef(new Map());
  const mounted = useRef(false);
  const copying = useRef(false);
  const closeTimer = useRef(null);

  useEffect(() => {
    mounted.current = true;
    let alive = true;
    const load = async () => {
      const [clips, shots] = await Promise.all([api.getClips().catch(() => []), api.getScreenshots().catch(() => [])]);
      // a copy moves to the front: not while its "Copied" is showing
      if (!alive || copying.current) return;
      setItems([...clips.map(fromClip), ...shots.map(fromShot)].sort((a, b) => b.at - a.at));
    };
    load();
    const timer = setInterval(load, REFRESH_MS);
    // a window that hides tells the list nothing of the pointer leaving it
    window.addEventListener("blur", hideTip);
    return () => {
      alive = false;
      mounted.current = false;
      clearInterval(timer);
      window.removeEventListener("blur", hideTip);
      for (const pending of [closeTimer, tipTimer, crossing]) clearTimeout(pending.current);
    };
  }, []);

  function hideTip() {
    clearTimeout(tipTimer.current);
    tipTimer.current = null;
    setTip(false);
  }

  // moved by hand, so that a moving pointer does not draw the list again and again
  const showTip = (at) => {
    const box = tipBox.current;
    const room = section.current?.getBoundingClientRect();
    if (!box || !room) return;
    const { x, y } = placeTip(at, { width: box.offsetWidth, height: box.offsetHeight }, room);
    box.style.transform = `translate(${x}px, ${y}px)`;
    tipTimer.current ??= setTimeout(() => setTip(true), TIP_DELAY_MS);
  };

  const copy = async (item) => {
    if (copying.current || !item) return;
    copying.current = true;
    clearTimeout(crossing.current);
    hideTip();
    setChosen(item.key);
    try {
      await item.copy();
      if (!mounted.current) return;
      setCopied(item.key);
      closeTimer.current = setTimeout(() => api.hideSpotlight(), COPIED_MS);
    } catch (e) {
      copying.current = false;
      onError(errorMessage(e));
    }
  };

  const choose = (value) => {
    setFilter(FILTERS.find((f) => f.value === value));
    byKeys.current = true;
    setChosen(null);
    if (list.current) list.current.scrollTop = 0;
  };

  const visible = (filter.kinds ? items?.filter((item) => filter.kinds.includes(item.kind)) : items) ?? [];
  const byKey = (key) => visible.find((item) => item.key === key);
  const shown = byKey(chosen) ?? visible[0];

  // the keyboard's choice stays in view (scrollIntoView would also scroll the page)
  const [moved, setMoved] = useState(0);
  useLayoutEffect(() => {
    const row = rows.current.get(shown?.key);
    if (!moved || !row || !list.current) return;
    const [box, at] = [list.current.getBoundingClientRect(), row.getBoundingClientRect()];
    if (at.top < box.top) list.current.scrollTop -= box.top - at.top;
    else if (at.bottom > box.bottom) list.current.scrollTop += at.bottom - box.bottom;
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a key press scrolls
  }, [moved]);

  useImperativeHandle(ref, () => ({
    onKeyDown: (e) => Boolean(filterMenu.current?.onKeyDown(e)),
    move: (delta) => {
      const next = visible[moveSelection(visible.length, visible.indexOf(shown), delta)];
      if (!next) return;
      byKeys.current = true;
      clearTimeout(crossing.current);
      hideTip();
      setChosen(next.key);
      setMoved((n) => n + 1);
    },
    copy: () => copy(shown),
  }));

  const keyAt = (el) => el?.closest?.("[data-key]")?.dataset.key;

  const onPointer = (e) => {
    const [at, last] = [{ x: e.clientX, y: e.clientY }, pointer.current];
    // WebKit repeats the last move when something scrolls under the pointer
    if (last && last.x === at.x && last.y === at.y) return;
    pointer.current = at;
    byKeys.current = false;
    clearTimeout(crossing.current);
    const key = keyAt(e.target);
    if (!key) {
      hideTip();
      return;
    }
    showTip(at);
    const toPreview = last && at.x - last.x > Math.abs(at.y - last.y);
    if (toPreview && key !== shown?.key) crossing.current = setTimeout(() => setChosen(key), CROSSING_MS);
    else setChosen(key);
  };

  const onPointerGone = () => {
    pointer.current = null;
    clearTimeout(crossing.current);
    hideTip();
  };

  // the wheel brings another row under a resting pointer
  const onListScroll = () => {
    if (byKeys.current || !pointer.current) return;
    const key = keyAt(document.elementFromPoint(pointer.current.x, pointer.current.y));
    if (key) setChosen(key);
  };

  return (
    <motion.div
      ref={section}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.1 }}
      onMouseDown={(e) => e.preventDefault()}
      className="flex flex-col gap-3 border-t border-separator py-3"
    >
      <div className="flex h-6 shrink-0 items-center justify-between gap-3 pr-4 pl-[14px]">
        <span className="text-[11px] leading-[16px] text-secondary">Clipboard history</span>
        <Select
          ref={filterMenu}
          label="Show"
          value={filter.value}
          options={FILTERS}
          onChange={choose}
          buttonClassName="h-6 rounded-[6px] bg-fill px-2.5 hover:bg-fill-strong"
        />
      </div>
      {visible.length === 0 ? (
        <div style={{ height: BODY_HEIGHT }} className="flex items-center justify-center text-[11px] text-secondary">
          {items && filter.empty}
        </div>
      ) : (
        <div style={{ height: BODY_HEIGHT }} className="flex">
          <div
            ref={list}
            role="listbox"
            aria-label="Clipboard history"
            style={{ width: LIST_WIDTH }}
            onMouseMove={onPointer}
            onMouseLeave={onPointerGone}
            onWheel={() => (byKeys.current = false)}
            onScroll={onListScroll}
            className="scroll-hidden flex shrink-0 flex-col px-2"
          >
            {visible.map((item) => (
              <Row
                key={item.key}
                item={item}
                selected={item === shown}
                copied={item.key === copied}
                rowRef={(el) => (el ? rows.current.set(item.key, el) : rows.current.delete(item.key))}
                onClick={() => copy(item)}
              />
            ))}
          </div>
          <Preview key={shown.key} item={shown} />
        </div>
      )}
      {createPortal(
        <div
          ref={tipBox}
          role="tooltip"
          className={cx(
            "pointer-events-none fixed top-0 left-0 z-50 rounded-[6px] border-[0.5px] border-separator-strong bg-raised px-2 py-[3px] text-[11px] leading-[16px] whitespace-nowrap text-label shadow-control transition-opacity duration-100",
            tip ? "opacity-100" : "opacity-0",
          )}
        >
          Click to copy
        </div>,
        document.body,
      )}
    </motion.div>
  );
});
