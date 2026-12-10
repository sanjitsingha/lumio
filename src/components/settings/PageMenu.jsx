import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { CircleHelp, Settings as Gear } from "lucide-react";
import { Checkbox } from "../common/controls";
import { useSettings, useUpdateSettings } from "../../hooks/useSettings";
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

/**
 * Uninstall, at the window's bottom right of an app's page, just before its
 * help button. It asks first, and whether to erase the app's data too
 * (`erase`, which says what that is, and `onErase`, which does it); kept, the
 * data is there again once Addons installs the app again. An app that keeps
 * nothing has no `erase`, and is not asked about it.
 */
export function UninstallApp({ app, name, erase, onErase }) {
  const settings = useSettings();
  const update = useUpdateSettings();
  const [asking, setAsking] = useState(false);
  const [erasing, setErasing] = useState(false);
  const cancel = useRef(null);
  useEffect(() => {
    if (asking) cancel.current?.focus();
  }, [asking]);
  const uninstall = async () => {
    setAsking(false);
    if (erasing) await onErase?.();
    const removed = settings?.addons?.removed ?? [];
    update({ addons: { removed: [...removed.filter((r) => r !== app), app] } });
  };
  return (
    <>
      <button
        type="button"
        onClick={() => {
          setErasing(false);
          setAsking(true);
        }}
        className="fixed right-[52px] bottom-3 z-40 flex h-[30px] items-center rounded-[7px] px-2.5 text-[12.5px] text-secondary hover:text-danger"
      >
        Uninstall
      </button>
      {asking &&
        createPortal(
          <div
            onMouseDown={(e) => e.target === e.currentTarget && setAsking(false)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                setAsking(false);
              }
            }}
            className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6"
          >
            <div role="alertdialog" aria-modal="true" aria-label={`Uninstall ${name}`} className="w-[360px] rounded-[10px] border-[0.5px] border-separator-strong bg-raised p-5 shadow-panel">
              <h2 className="text-[14px] font-semibold text-label">Uninstall {name}?</h2>
              <p className="mt-1.5 text-[12.5px] leading-[18px] text-secondary">
                {name} leaves Lummo: the sidebar, Spotlight and its shortcuts. Install it again from Addons.
              </p>
              {erase && (
                <label className="mt-4 flex cursor-default items-start gap-2.5">
                  <span className="mt-[1px]">
                    <Checkbox checked={erasing} onChange={setErasing} label={`Erase ${erase}`} />
                  </span>
                  <span className="text-[12.5px] leading-[18px] text-label">
                    Erase {erase} too
                    <span className="block text-[11.5px] text-secondary">{erasing ? "It cannot be brought back." : `Kept, ${erase} come back when you install it again.`}</span>
                  </span>
                </label>
              )}
              <div className="mt-5 flex justify-end gap-2">
                <button ref={cancel} type="button" onClick={() => setAsking(false)} className="h-[28px] rounded-[6px] bg-fill-strong px-3.5 text-[12.5px] text-label hover:bg-white/[0.16]">
                  Cancel
                </button>
                <button type="button" onClick={uninstall} className="h-[28px] rounded-[6px] bg-danger px-3.5 text-[12.5px] font-medium text-white hover:brightness-110">
                  Uninstall
                </button>
              </div>
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
