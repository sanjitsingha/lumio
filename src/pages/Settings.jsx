import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { TriangleAlert, X } from "lucide-react";
import { Sidebar, PANES } from "../components/settings/Sidebar";
import GeneralPane from "../components/settings/panes/GeneralPane";
import SpotlightPane from "../components/settings/panes/SpotlightPane";
import CapsLockPane from "../components/settings/panes/CapsLockPane";
import ShortcutsPane from "../components/settings/panes/ShortcutsPane";
import AiPane from "../components/settings/panes/AiPane";
import AddonsPane from "../components/settings/panes/AddonsPane";
import AutoQuitPane from "../components/settings/panes/AutoQuitPane";
import FocusPane from "../components/settings/panes/FocusPane";
import DownloadAnyPane from "../components/settings/panes/DownloadAnyPane";
import SuperSnippetPane from "../components/settings/panes/SuperSnippetPane";
import KeyClickPane from "../components/settings/panes/KeyClickPane";
import NotchPane from "../components/settings/panes/NotchPane";
import About from "./About";
import { Toaster } from "../components/common/Toaster";
import { useSettingsState } from "../hooks/useSettings";
import { usePlatform } from "../hooks/usePlatform";
import { settingsStore } from "../stores/settingsStore";
import { EVENTS, subscribe } from "../services/events";
import { useUpdates } from "../hooks/useUpdates";
import { toast } from "../stores/toastStore";

const validPane = (id) => (PANES.some((p) => p.id === id) ? id : "general");
/** "supersnippet/new": the page, and the view of it to show (the commands of its Shortcuts section). */
const parseTarget = (target = "") => {
  const [id, view = null] = target.split("/");
  return { pane: validPane(id), view, at: Date.now() };
};

export default function SettingsPage() {
  const { settings, notices } = useSettingsState();
  const platform = usePlatform();
  const [pane, setPane] = useState(() => parseTarget(window.location.hash.slice(1)).pane);
  // a view asked for, which its page takes in (`openAt`)
  const [request, setRequest] = useState(() => parseTarget(window.location.hash.slice(1)));
  const updates = useUpdates();

  useEffect(() => {
    const offNavigate = subscribe(EVENTS.navigate, (target) => {
      const next = parseTarget(target);
      setPane(next.pane);
      setRequest(next);
    });
    const offNotice = subscribe(EVENTS.notice, (message) => toast.info(message));
    return () => {
      offNavigate();
      offNotice();
    };
  }, []);

  if (!settings) return null;

  // an uninstalled app leaves the sidebar, and its page gives way to Addons;
  // so does an app this copy leaves out (Download Any in the Store's)
  const removed = [...(settings.addons?.removed ?? []), ...(platform?.unavailableApps ?? [])];
  const shownPane = removed.includes(pane) ? "addons" : pane;
  const content = {
    general: <GeneralPane />,
    spotlight: <SpotlightPane />,
    capslock: <CapsLockPane />,
    shortcuts: <ShortcutsPane />,
    ai: <AiPane />,
    addons: <AddonsPane onOpen={setPane} />,
    autoquit: <AutoQuitPane openAt={request.pane === "autoquit" ? request : null} />,
    focus: <FocusPane />,
    downloadany: <DownloadAnyPane openAt={request.pane === "downloadany" ? request : null} />,
    supersnippet: <SuperSnippetPane openAt={request.pane === "supersnippet" ? request : null} />,
    keyclick: <KeyClickPane />,
    notch: <NotchPane />,
    about: <About updates={updates} />,
  }[shownPane];
  // the notch exists only in some builds
  const panes = PANES.filter((p) => (p.id !== "notch" || platform?.notchAvailable) && !removed.includes(p.id));

  return (
    <div className="flex h-full">
      <Sidebar
        active={shownPane}
        onSelect={setPane}
        panes={panes}
      />
      <main className="scroll-area relative flex-1">
        <div className="mx-auto max-w-[620px] px-8 pt-7 pb-10">
          {notices.length > 0 && (
            <div className="mb-5 flex gap-2.5 rounded-[6px] border-[0.5px] border-warning/40 bg-warning/10 px-3.5 py-2.5">
              <TriangleAlert size={15} className="mt-[1px] shrink-0 text-warning" />
              <div className="flex-1 text-[12px] leading-[16px] text-label">
                {notices.map((n) => (
                  <p key={n}>{n}</p>
                ))}
              </div>
              <button type="button" aria-label="Dismiss" onClick={() => settingsStore.dismissNotices()} className="text-secondary">
                <X size={14} />
              </button>
            </div>
          )}
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={shownPane}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.14, ease: "easeOut" }}
            >
              {content}
            </motion.div>
          </AnimatePresence>
        </div>
      </main>
      <Toaster />
    </div>
  );
}
