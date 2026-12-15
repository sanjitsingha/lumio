import { useEffect, useState } from "react";
import { Button, Group, KeyCaps, Row, ToggleRow } from "../../common/controls";
import { PANES, PaneIcon } from "../Sidebar";
import { AppShortcuts } from "../CommandGroups";
import { PageHelp, UninstallApp } from "../PageMenu";
import { useSettings } from "../../../hooks/useSettings";
import { usePlatform } from "../../../hooks/usePlatform";
import { api, errorMessage } from "../../../services/tauri";
import { shortcutKeys } from "../../../utils/keys";
import { toast } from "../../../stores/toastStore";
import { CLICK_WITH_KEYBOARD } from "../../../utils/keyClick";

const pane = PANES.find((p) => p.id === "keyclick");

/** The keys that work while the labels are shown. */
const KEYS = [
  { keys: ["F", "J"], name: "Type a label", text: "Clicks the button, link or field it is on." },
  { keys: ["Shift"], name: "Hold Shift as you type it", text: "Right-clicks it instead." },
  { keys: ["Backspace"], name: "Backspace", text: "Takes back the last letter." },
  { keys: ["Esc"], name: "Esc", text: "Hides the labels. So does any other key, or a click." },
];
/** On Linux a move of the mouse hides them too: any input that is not a label's key does. */
const LINUX_ESC = "Hides the labels. So does any other key, a click or a move of the mouse.";

function Header({ hotkey, os }) {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
      <p className="mt-1 max-w-[440px] text-[12px] text-secondary">
        Key Click puts a short label on every button, link and field of the window in front. Type a label and Lummo clicks it.
      </p>
      <div className="mt-3 flex items-center gap-2 text-[12px] text-secondary">
        {hotkey ? (
          <>
            Press <KeyCaps keys={shortcutKeys(hotkey, os)} size="sm" /> in any app
          </>
        ) : (
          "Add a hotkey below to use it in any app"
        )}
      </div>
    </div>
  );
}

/** Key Click: labels on what can be clicked in the window in front, clicked by typing them. */
export default function KeyClickPane() {
  const settings = useSettings();
  const os = usePlatform()?.os;
  const hotkey = settings?.shortcuts?.bindings?.[CLICK_WITH_KEYBOARD];
  const tryIt = () => api.showClickLabels().catch((e) => toast.error(errorMessage(e)));
  const access = useBrowserAccess(os);
  return (
    <div>
      <Header hotkey={hotkey} os={os} />
      {/* on Linux the Settings window shows only its title bar's buttons to screen readers */}
      {os !== "linux" && (
        <Group title="Try It">
          <Row label="Label this window" description="Shows the labels on the Settings window. Type one to click it, or press Esc.">
            <Button variant="primary" onClick={tryIt}>
              Show Labels
            </Button>
          </Row>
        </Group>
      )}
      {access.on !== null && (
        <Group title="Browsers">
          <ToggleRow
            label="Chrome-type browsers"
            description="Lets Chrome, Brave, Edge, Helium and apps built on them show their buttons to Key Click. Restart a browser after turning this on."
            checked={access.on}
            onChange={access.set}
          />
        </Group>
      )}
      <Group title="While the labels are shown">
        {KEYS.map(({ keys, name, text }) => (
          <Row key={name} label={name} description={os === "linux" && keys[0] === "Esc" ? LINUX_ESC : text}>
            <KeyCaps keys={keys} size="sm" />
          </Row>
        ))}
      </Group>
      <AppShortcuts
        commands={[
          { id: CLICK_WITH_KEYBOARD, title: "Click with Keyboard" },
          { id: "lummo:keyclick", title: "Open Key Click" },
        ]}
      />
      <UninstallApp app="keyclick" name="Key Click" />
      <PageHelp label="Key Click Help">
        <Help os={os} />
      </PageHelp>
    </div>
  );
}

/** Linux only: the system setting that makes Chromium show its buttons. */
function useBrowserAccess(os) {
  const [on, setOn] = useState(null);
  useEffect(() => {
    if (os !== "linux") return;
    api.getBrowserAccess().then(setOn).catch(() => setOn(null));
  }, [os]);
  const set = (next) => {
    setOn(next);
    api
      .setBrowserAccess(next)
      .then(() => next && toast.success("Restart your browser to use Key Click in it."))
      .catch((e) => {
        setOn(!next);
        toast.error(errorMessage(e));
      });
  };
  return { on, set };
}

/** What the help button at the bottom right tells. */
function Help({ os }) {
  if (os === "linux") return <LinuxHelp />;
  return (
    <>
      <h2 className="text-[13px] font-semibold text-label">Key Click</h2>
      <p className="mt-1 text-[12px] leading-[16px] text-secondary">
        Press the hotkey for Click with Keyboard, or find it in Spotlight. Every button, link, tab, menu item and field of the window in front gets a label
        of one or two letters. Type a label to click it.
      </p>
      <p className="mt-2 text-[12px] leading-[16px] text-secondary">
        Lummo finds them the way screen readers do, so it works in apps that tell Windows about their buttons: File Explorer, Settings, Office, browsers and
        most others. A menu that opens gets its own labels when you press the hotkey again.
      </p>
      <p className="mt-2 text-[12px] leading-[16px] text-secondary">
        Apps that run as administrator cannot be clicked from Lummo, as Windows keeps other apps out of them.
      </p>
    </>
  );
}

function LinuxHelp() {
  return (
    <>
      <h2 className="text-[13px] font-semibold text-label">Key Click</h2>
      <p className="mt-1 text-[12px] leading-[16px] text-secondary">
        Press the hotkey for Click with Keyboard, or find it in Spotlight. Every button, link, tab and field of the window in front gets a label of one or
        two letters. Type a label to click it.
      </p>
      <p className="mt-2 text-[12px] leading-[16px] text-secondary">
        Lummo finds them the way screen readers do, so it works in apps that tell the system about their buttons: Files, System Settings, AppCenter, VS
        Code, Firefox, LibreOffice and most others. Chrome and browsers built on it show their buttons only with Chrome-type browsers turned on above, from
        their next start.
      </p>
    </>
  );
}
