import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { motion } from "framer-motion";
import { placeMenu } from "./controls";
import { cx } from "../../utils/cx";

/** Kept from the window's edges, as `placeMenu` keeps its menus. */
const EDGE = 8;

/**
 * A button that opens a menu of commands: `entries` of `{ icon, label,
 * detail, title, onSelect }`. The menu opens in a layer over the window, below
 * the button or above it where there is more room, lined up with the button's
 * left edge (`align="start"`) or right edge (`"end"`). Like a dropdown, the
 * focus stays on the button, which handles the keyboard. `className` may be a
 * function of whether the menu is open.
 */
export function MenuButton({ label, menuLabel = label, title, entries, align = "start", className, children }) {
  const id = useId();
  const button = useRef(null);
  const menu = useRef(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [place, setPlace] = useState(null);
  const last = entries.length - 1;
  const itemId = (i) => `${id}-item-${i}`;

  const show = (at) => {
    setActive(at);
    setPlace(null);
    setOpen(true);
  };
  const choose = (entry) => {
    setOpen(false);
    entry.onSelect();
  };

  useLayoutEffect(() => {
    if (!open) return;
    const placed = placeMenu(button.current, menu.current);
    if (align === "start") {
      const left = button.current.getBoundingClientRect().left;
      placed.left = Math.max(EDGE, Math.min(left, window.innerWidth - menu.current.offsetWidth - EDGE));
    }
    setPlace(placed);
  }, [open, align]);

  useEffect(() => {
    if (!open) return undefined;
    const close = () => setOpen(false);
    const onPress = (e) => {
      if (!menu.current?.contains(e.target) && !button.current?.contains(e.target)) close();
    };
    const onScroll = (e) => {
      if (!menu.current?.contains(e.target)) close();
    };
    document.addEventListener("pointerdown", onPress);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("pointerdown", onPress);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  useEffect(() => {
    if (open && place && active >= 0) menu.current?.children[active]?.scrollIntoView?.({ block: "nearest" });
  }, [open, place, active]);

  const onKeyDown = (e) => {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        show(e.key === "ArrowUp" ? last : 0);
      }
      return;
    }
    const moves = { ArrowDown: active < last ? active + 1 : 0, ArrowUp: active > 0 ? active - 1 : last, Home: 0, End: last };
    if (e.key in moves) {
      e.preventDefault();
      setActive(moves[e.key]);
    } else if ((e.key === "Enter" || e.key === " ") && active >= 0) {
      e.preventDefault();
      choose(entries[active]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      // the menu closes; whatever the button is in does not hear it
      e.stopPropagation();
      setOpen(false);
    } else if (e.key === "Tab") setOpen(false);
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        aria-label={label}
        title={title}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? `${id}-menu` : undefined}
        aria-activedescendant={open && active >= 0 ? itemId(active) : undefined}
        // a click from the keyboard (Enter, Space) opens it with the first item ready
        onClick={(e) => (open ? setOpen(false) : show(e.detail === 0 ? 0 : -1))}
        onKeyDown={onKeyDown}
        className={typeof className === "function" ? className(open) : className}
      >
        {children}
      </button>
      {open &&
        createPortal(
          <motion.div
            ref={menu}
            id={`${id}-menu`}
            role="menu"
            aria-label={menuLabel}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ duration: 0.1 }}
            // keeps the focus, and with it the keyboard, on the button
            onMouseDown={(e) => e.preventDefault()}
            style={place ?? { left: 0, top: 0, visibility: "hidden" }}
            className="fixed z-50 max-w-[320px] min-w-[220px] overflow-y-auto rounded-[6px] border-[0.5px] border-separator-strong bg-raised p-1 shadow-panel [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          >
            {entries.map((entry, i) => (
              <div
                key={entry.label}
                id={itemId(i)}
                role="menuitem"
                title={entry.title}
                onMouseEnter={() => setActive(i)}
                onMouseLeave={() => setActive(-1)}
                onClick={() => choose(entry)}
                className={cx(
                  "flex h-[28px] items-center gap-2 rounded-[4px] px-2 text-[12.5px] whitespace-nowrap text-label",
                  i === active && "bg-fill-strong",
                )}
              >
                {entry.icon && <entry.icon size={14} aria-hidden className="shrink-0 text-secondary" />}
                <span className="shrink-0">{entry.label}</span>
                {entry.detail && (
                  <span className={cx("ml-auto min-w-0 truncate pl-3 text-secondary", entry.code ? "font-mono text-[11px]" : "text-[12px]")}>
                    {entry.detail}
                  </span>
                )}
              </div>
            ))}
          </motion.div>,
          document.body,
        )}
    </>
  );
}
