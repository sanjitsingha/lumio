import { createPortal } from "react-dom";
import { Settings as Gear } from "lucide-react";
import { MenuButton } from "../common/Menu";
import { cx } from "../../utils/cx";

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
        className={(open) =>
          cx(
            "flex h-[30px] w-[30px] items-center justify-center rounded-[7px] text-secondary hover:bg-fill-strong hover:text-label",
            open && "bg-fill-strong text-label",
          )
        }
      >
        <Gear size={16} aria-hidden />
      </MenuButton>
    </div>,
    document.body,
  );
}
