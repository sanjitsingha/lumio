import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { CircleHelp, Settings as Gear } from "lucide-react";
import { MenuButton } from "../common/Menu";
import { cx } from "../../utils/cx";

/** The round-cornered button at the window's bottom right. */
const CORNER_BUTTON = "flex h-[30px] w-[30px] items-center justify-center rounded-[7px] text-secondary hover:bg-fill-strong hover:text-label";

/**
 * The help button at the window's bottom right of an app's page, for a page
 * with no settings of its own there: it opens a card of `children` above it,
 * which the button, Esc or a click elsewhere closes.
 */
export function PageHelp({ label, children }) {
  const [open, setOpen] = useState(false);
  const corner = useRef(null);
  const id = useId();

  useEffect(() => {
    if (!open) return undefined;
    const away = (e) => corner.current?.contains(e.target) || setOpen(false);
    // Esc closes the card and nothing else, such as the editor under it
    const escape = (e) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", escape, true);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", escape, true);
    };
  }, [open]);

  return createPortal(
    <div ref={corner} className="fixed right-3 bottom-3 z-40 flex flex-col items-end">
      {open && (
        <div
          id={id}
          role="dialog"
          aria-label={label}
          className="mb-2 max-h-[calc(100vh-72px)] w-[300px] overflow-y-auto rounded-[8px] border-[0.5px] border-separator-strong bg-raised p-3.5 shadow-panel"
        >
          {children}
        </div>
      )}
      <button
        type="button"
        title="Help"
        aria-label="Help"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
        className={cx(CORNER_BUTTON, open && "bg-fill-strong text-label")}
      >
        <CircleHelp size={16} aria-hidden />
      </button>
    </div>,
    document.body,
  );
}

/**
 * The gear at the window's bottom right of an app's page, and its menu of
 * `entries` (as `MenuButton` takes them). It is put over the page rather than
 * in it, so the page's animation does not carry it.
 */
export function PageMenu({ label, entries }) {
  return createPortal(
    <div className="fixed right-3 bottom-3 z-40">
      <MenuButton
        label="Settings"
        title="Settings"
        menuLabel={label}
        entries={entries}
        align="end"
        className={(open) => cx(CORNER_BUTTON, open && "bg-fill-strong text-label")}
      >
        <Gear size={16} aria-hidden />
      </MenuButton>
    </div>,
    document.body,
  );
}
