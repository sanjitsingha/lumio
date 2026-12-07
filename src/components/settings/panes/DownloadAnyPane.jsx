import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ArrowLeft, ChevronRight, Download, FolderOpen, LoaderCircle, Play, Search, Trash2, X } from "lucide-react";
import { Button, Group, Row, Select, ToggleRow } from "../../common/controls";
import { PANES, PaneIcon } from "../Sidebar";
import { PageHelp, UninstallApp } from "../PageMenu";
import { AppShortcuts } from "../CommandGroups";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { useDownloadAny } from "../../../hooks/useDownloadAny";
import { api, errorMessage } from "../../../services/tauri";
import { EVENTS, subscribe } from "../../../services/events";
import { toast } from "../../../stores/toastStore";
import { choiceGroups, choiceSize, durationName, shortName, jobLine, looksLikeYouTube, setupLine, setupSize } from "../../../utils/downloadAny";
import { cx } from "../../../utils/cx";

const pane = PANES.find((p) => p.id === "downloadany");
/** The same box as Super Snippet's fields: a thin light gray border. */
const FIELD =
  "h-[30px] rounded-[5px] border border-separator-strong bg-surface focus:border-white/35 focus-within:border-white/35 text-[13px] text-label outline-none placeholder:text-tertiary dark:bg-raised";
/** The dropdowns' buttons: no background, gray under the pointer (not when there is only one choice). */
const SELECT = "h-[26px] justify-between rounded-[5px] px-2.5 enabled:hover:bg-fill-strong";
/** The link and the video found for it, kept while other pages are shown. */
let kept = { link: "", video: null, view: null };

function Header() {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
      <p className="mt-1 text-[12px] text-secondary">Download Any saves a YouTube video at any size it has, its sound as an MP3, or its thumbnail.</p>
    </div>
  );
}

/** A page under Download Any's: the way back, and its name. */
function SubHeader({ title, onBack, children }) {
  return (
    <div className="mb-5 flex items-center gap-2 pt-1">
      {onBack && (
      <button
        type="button"
        onClick={onBack}
        aria-label="Back to Download Any"
        title="Back"
        className="flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-secondary hover:bg-fill-strong hover:text-label"
      >
        <ArrowLeft size={16} aria-hidden />
      </button>
      )}
      <h2 className="text-[15px] font-semibold text-label">{title}</h2>
      {children}
    </div>
  );
}

/** A search box like Super Snippet's, from the title to the end of the header. */
function SearchBox({ value, onChange, label }) {
  return (
    <div className="ml-20 flex min-w-0 flex-1 items-center gap-1.5 rounded-[5px] border border-separator-strong bg-surface focus:border-white/35 focus-within:border-white/35 px-2.5 py-[5px] text-secondary dark:bg-raised">
      <Search size={13} aria-hidden className="shrink-0" />
      <input
        aria-label={label}
        placeholder={label}
        value={value}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && value) {
            e.preventDefault();
            e.stopPropagation();
            onChange("");
          }
        }}
        className="min-w-0 flex-1 bg-transparent text-[13px] text-label outline-none placeholder:text-tertiary"
      />
      {value && (
        <button type="button" aria-label="Clear search" onClick={() => onChange("")} className="shrink-0 hover:text-label">
          <X size={13} />
        </button>
      )}
    </div>
  );
}

/** One of the Actions rows: Download Any's icon, the name, and an arrow to the page it opens. */
function ActionRow({ label, onClick }) {
  return (
    <button type="button" onClick={onClick} className="flex min-h-[44px] w-full items-center gap-2.5 px-3.5 py-2.5 text-left hover:bg-fill">
      <PaneIcon icon={pane.icon} size={20} />
      <span className="mr-auto min-w-0 truncate text-[13px] text-label">{label}</span>
      <ChevronRight size={15} className="shrink-0 text-tertiary" aria-hidden />
    </button>
  );
}

/** How far something is, from 0 to 1; null while that is not known. */
function ProgressBar({ value }) {
  return (
    <div className="mt-2 h-[4px] overflow-hidden rounded-full bg-fill-strong">
      {value == null ? (
        <div className="h-full w-full animate-pulse rounded-full bg-accent/50" />
      ) : (
        <div className="h-full rounded-full bg-accent transition-[width] duration-150" style={{ width: `${value * 100}%` }} />
      )}
    </div>
  );
}

/** "yt-dlp, Deno and FFmpeg". */
const toolNames = (missing) => {
  const names = missing.map((t) => t.name);
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0];
};

/** Downloading the tools, once. */
function SetUp({ state, onSetUp }) {
  const { setup, missing } = state;
  const running = setup.state === "running";
  const progress = running && setup.total ? setup.done / setup.total : null;
  return (
    <Group>
      <div className="px-3.5 py-3">
        <div className="flex items-start gap-4">
          <div className="min-w-0 flex-1">
            <div className="text-[13px] text-label">Set up Download Any</div>
            <div className="mt-0.5 text-[11.5px] leading-[15px] font-light text-secondary">
              Download Any works with {toolNames(missing)}, free tools that download and convert videos. They are downloaded
              once ({setupSize(missing)}) and kept up to date.
            </div>
          </div>
          <Button variant="primary" icon={Download} busy={running} onClick={onSetUp}>
            {setup.state === "failed" ? "Try Again" : "Set Up"}
          </Button>
        </div>
        {running && (
          <>
            <ProgressBar value={progress} />
            <div className="mt-1.5 text-[11px] text-secondary tabular-nums">{setupLine(setup)}</div>
          </>
        )}
        {setup.state === "failed" && <div className="mt-2 text-[11.5px] leading-[15px] text-danger">{setup.message}</div>}
      </div>
    </Group>
  );
}

function LinkForm({ link, onLink, onLookUp, busy, disabled }) {
  const onPaste = (e) => {
    const text = e.clipboardData.getData("text");
    if (!looksLikeYouTube(text)) return;
    // a pasted link is looked up at once
    e.preventDefault();
    onLink(text.trim());
    onLookUp(text.trim());
  };
  return (
    <form
      className="mb-5 flex gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (link.trim()) onLookUp(link.trim());
      }}
    >
      <input
        value={link}
        onChange={(e) => onLink(e.target.value)}
        onPaste={onPaste}
        placeholder="Paste a YouTube link"
        aria-label="YouTube link"
        spellCheck={false}
        autoComplete="off"
        disabled={disabled}
        className={cx(FIELD, "min-w-0 flex-1 px-2.5", disabled && "opacity-40")}
      />
      <button
        type="submit"
        disabled={disabled || busy || !link.trim()}
        className="flex h-[30px] shrink-0 items-center gap-1.5 rounded-[7px] px-4 text-[12.5px] font-medium whitespace-nowrap text-label enabled:hover:bg-fill-strong disabled:opacity-45"
      >
        {busy ? <LoaderCircle size={13} className="animate-spin" aria-hidden /> : <Search size={13} strokeWidth={2.25} aria-hidden />}
        {busy ? "Looking Up" : "Look Up"}
      </button>
    </form>
  );
}

/**
 * The video, and under it what to download of it: Video, Audio or Thumbnail;
 * then which resolution (one choice for audio and for the thumbnail); then Download.
 */
function VideoCard({ video, jobs, onDownload }) {
  const groups = choiceGroups(video);
  const [kind, setKind] = useState(groups[0]?.kind);
  const [choiceId, setChoiceId] = useState(groups[0]?.choices[0]?.id);
  const group = groups.find((g) => g.kind === kind) ?? groups[0];
  const choice = group?.choices.find((c) => c.id === choiceId) ?? group?.choices[0];
  const onKind = (next) => {
    setKind(next);
    setChoiceId(groups.find((g) => g.kind === next)?.choices[0]?.id);
  };
  // the download of this video going on, the latest first
  const job = [...jobs].reverse().find((j) => j.state === "running" && j.videoId === video.id);
  const going = Boolean(choice && job && job.kind === choice.kind && job.label === choice.label);
  // between the click and the download showing up
  const [starting, setStarting] = useState(false);
  const start = () => {
    setStarting(true);
    Promise.resolve(onDownload(choice)).finally(() => setStarting(false));
  };
  const percent = job?.progress != null ? Math.round(job.progress * 100) : null;
  const about = [video.channel, durationName(video.duration)].filter(Boolean).join(" · ");
  return (
    <>
      <section aria-label="Video" className="relative mb-3 flex gap-3.5 overflow-hidden rounded-[6px] bg-surface p-3">
        {/* a darker shade of the card fills it as the download goes */}
        {job && (
          <div
            aria-hidden
            style={{ width: percent != null ? `${Math.max(percent, 2)}%` : "100%" }}
            className={cx("absolute inset-y-0 left-0 bg-black/30 transition-[width] duration-500 ease-out", percent == null && "animate-pulse")}
          />
        )}
        {video.preview ? (
          <img src={video.preview} alt="" draggable={false} className="relative h-[90px] w-[160px] shrink-0 rounded-[4px] object-cover" />
        ) : (
          <div className="relative h-[90px] w-[160px] shrink-0 rounded-[4px] bg-fill" />
        )}
        <div className="relative min-w-0 flex-1 py-0.5">
          <div className="selectable line-clamp-3 text-[14px] leading-[19px] font-semibold break-words text-label">{video.title}</div>
          {about && <div className="mt-1 text-[12px] text-secondary">{about}</div>}
          {job && (
            <div role="status" className="mt-1.5 flex items-center gap-1.5 text-[12px] text-label tabular-nums">
              <LoaderCircle size={12} className="shrink-0 animate-spin" aria-hidden />
              <span className="truncate">
                {job.stage || "Downloading"}
                {percent != null && ` · ${percent}%`}
              </span>
            </div>
          )}
        </div>
      </section>
      {choice && (
        <section aria-label="Download" className="mb-5 flex items-center gap-2 py-1">
          <Select
            label="Type"
            value={group.kind}
            options={groups.map((g) => ({ value: g.kind, label: g.title }))}
            onChange={onKind}
            buttonClassName={SELECT}
          />
          <Select
            label={{ video: "Resolution", audio: "Format", thumbnail: "Size" }[group.kind]}
            value={choice.id}
            options={group.choices.map((c) => ({ value: c.id, label: c.label }))}
            onChange={setChoiceId}
            locked={group.choices.length < 2}
            buttonClassName={SELECT}
          />
          <span className="min-w-0 flex-1 truncate pl-1 text-[12px] tabular-nums">
            {choiceSize(choice) && (
              <>
                <span className="text-secondary">File size </span>
                <span className="text-label">{choiceSize(choice)}</span>
              </>
            )}
          </span>
          <button
            type="button"
            disabled={going || starting}
            onClick={start}
            className="flex h-[30px] shrink-0 items-center gap-1.5 rounded-[7px] px-3 text-[12.5px] font-medium whitespace-nowrap text-label enabled:hover:bg-fill-strong disabled:opacity-60"
          >
            {(going || starting) && <LoaderCircle size={13} className="animate-spin" aria-hidden />}
            {going ? "Downloading" : starting ? "Starting" : "Download"}
          </button>
        </section>
      )}
    </>
  );
}

/** A button that is only an icon; what it does is its tooltip and its name for screen readers. */
function IconButton({ icon: Icon, label, onClick }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="flex h-[26px] w-[26px] items-center justify-center rounded-[5px] text-label hover:bg-fill-strong"
    >
      <Icon size={14} aria-hidden />
    </button>
  );
}

/** Asks before a download's file is deleted, in a popup over the page; Esc or a click outside keeps it. */
function ConfirmDelete({ name, onCancel, onDelete }) {
  const cancel = useRef(null);
  useEffect(() => cancel.current?.focus(), []);
  return createPortal(
    <div
      onMouseDown={(e) => e.target === e.currentTarget && onCancel()}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          onCancel();
        }
      }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6"
    >
      <div role="alertdialog" aria-modal="true" aria-label={`Delete ${name}`} className="w-[340px] rounded-[10px] border-[0.5px] border-separator-strong bg-raised p-5 shadow-panel">
        <h2 className="text-[14px] font-semibold break-words text-label">Delete “{name}”?</h2>
        <p className="mt-1.5 text-[12.5px] leading-[18px] text-secondary">The downloaded file is deleted from your computer and taken off the list.</p>
        <div className="mt-5 flex justify-end gap-2">
          <button ref={cancel} type="button" onClick={onCancel} className="h-[28px] rounded-[6px] bg-fill-strong px-3.5 text-[12.5px] text-label hover:bg-white/[0.16]">
            Cancel
          </button>
          <button type="button" onClick={onDelete} className="h-[28px] rounded-[6px] bg-danger px-3.5 text-[12.5px] font-medium text-white hover:brightness-110">
            Delete
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

function JobRow({ job }) {
  const act = (call) => call(job.id).catch((e) => toast.error(errorMessage(e)));
  const [deleting, setDeleting] = useState(false);
  const failed = job.state === "failed";
  return (
    <div className="px-3.5 py-2.5">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <div className="truncate text-[13px] text-label" title={job.fileName}>
            {shortName(job.fileName)}
          </div>
          <div className={cx("mt-0.5 text-[11.5px] leading-[15px] tabular-nums", failed ? "line-clamp-3 text-danger" : "truncate text-secondary")}>
            {jobLine(job)}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {job.state === "running" && (
            <IconButton icon={X} label="Stop" onClick={() => act(api.cancelDownload)} />
          )}
          {job.state === "done" && (
            <>
              <IconButton icon={FolderOpen} label="Show in Folder" onClick={() => act(api.revealDownload)} />
              <IconButton icon={Play} label="Open" onClick={() => act(api.openDownload)} />
              <IconButton icon={Trash2} label="Delete" onClick={() => setDeleting(true)} />
            </>
          )}
          {(failed || job.state === "cancelled") && (
            <Button icon={X} onClick={() => act(api.clearDownload)}>
              Remove
            </Button>
          )}
        </div>
      </div>
      {job.state === "running" && <ProgressBar value={job.progress} />}
      {deleting && (
        <ConfirmDelete
          name={shortName(job.fileName)}
          onCancel={() => setDeleting(false)}
          onDelete={() => {
            setDeleting(false);
            act(api.deleteDownload);
          }}
        />
      )}
    </div>
  );
}

function Downloads({ jobs, query = "" }) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = jobs.filter((j) => {
    const text = `${j.title ?? ""} ${j.fileName ?? ""} ${j.label ?? ""}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
  return (
    <section className="mb-5">
      <div className="overflow-hidden rounded-[6px] bg-surface [&>*+*]:border-t-[0.5px] [&>*+*]:border-separator">
        {jobs.length === 0 && <p className="px-3.5 py-3 text-[12.5px] text-secondary">Nothing downloaded yet.</p>}
        {jobs.length > 0 && shown.length === 0 && <p className="px-3.5 py-3 text-[12.5px] text-secondary">No downloads match your search.</p>}
        {shown.map((job) => (
          <JobRow key={job.id} job={job} />
        ))}
      </div>
    </section>
  );
}

/** Download Any: a YouTube video at any size it has, its sound as an MP3, or its thumbnail. */
/**
 * `inside` ("new" or "list") shows only that page, inside Spotlight, whose
 * way back (`onClose`) is to the search.
 */
export default function DownloadAnyPane({ openAt = null, inside = null, onClose }) {
  const settings = useSettings();
  const updateSettings = useUpdateSettings();
  const [state, setState] = useDownloadAny();
  const [link, setLink] = useState(kept.link);
  const [video, setVideo] = useState(kept.video);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(null);
  const asked = useRef(0);

  const onLink = (next) => {
    kept = { ...kept, link: next };
    setLink(next);
  };
  const lookUp = (text) => {
    // only the last look-up counts
    const n = ++asked.current;
    setBusy(true);
    setError(null);
    api
      .lookUpVideo(text)
      .then((found) => {
        if (n !== asked.current) return;
        kept = { ...kept, link: text, video: found };
        setVideo(found);
      })
      .catch((e) => n === asked.current && setError(errorMessage(e)))
      .finally(() => n === asked.current && setBusy(false));
  };

  // a link opened from Spotlight: taken when the page shows, or when it is told of one while showing
  useEffect(() => {
    const take = async () => {
      const taken = await api.takeDownloadLink().catch(() => null);
      if (!taken) return;
      kept = { ...kept, link: taken, video: null, view: "new" };
      setViewNow("new");
      setLink(taken);
      setVideo(null);
      // before Set Up it waits in the field
      const now = await api.getDownloadAny().catch(() => null);
      if (now?.ready) lookUp(taken);
    };
    take();
    return subscribe(EVENTS.downloadAnyLink, take);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- lookUp only uses refs and setters
  }, []);

  const download = (choice) =>
    api
      .startDownload(video.id, choice.id)
      .then(setState)
      .catch((e) => toast.error(errorMessage(e)));
  const setUp = () =>
    api
      .setUpDownloadAny()
      .then(setState)
      .catch((e) => toast.error(errorMessage(e)));
  const chooseFolder = () =>
    api
      .chooseDownloadFolder()
      .then(setState)
      .catch((e) => toast.error(errorMessage(e)));

  const ready = Boolean(state?.ready);
  const enabled = settings?.downloadAny?.enabled ?? true;
  // the main page, New Download or Downloads, kept while other pages are shown
  const [view, setViewNow] = useState(inside ?? kept.view);
  const [search, setSearch] = useState("");
  const setView = (next) => {
    if (inside) {
      if (next === null) onClose?.();
      return;
    }
    kept = { ...kept, view: next };
    setViewNow(next);
  };
  // a page asked for by a hotkey or an alias: New Download or Download History
  useEffect(() => {
    if (openAt?.view === "new") setView("new");
    else if (openAt?.view === "history") setView("list");
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new request
  }, [openAt?.at]);
  // Spotlight has no room for the help button in its corner
  const help = inside ? null : (
    <>
      {/* the files downloaded stay where they are */}
      <UninstallApp app="downloadany" name="Download Any" erase="its download history" onErase={() => api.clearDownload(null).catch(() => {})} />
      <PageHelp label="Download Any Help">
        <Help />
      </PageHelp>
    </>
  );

  if (view === "new") {
    return (
      <div>
        <SubHeader title="New Download" onBack={inside ? null : () => setView(null)} />
        {state && !ready && <SetUp state={state} onSetUp={setUp} />}
        {!enabled && <p className="mb-4 px-1 text-[12px] text-secondary">Download Any is turned off. Turn it on in Download Any's settings.</p>}
        <LinkForm link={link} onLink={onLink} onLookUp={lookUp} busy={busy} disabled={!ready || !enabled} />
        {error && <p className="-mt-3 mb-5 px-1 text-[12px] leading-[16px] text-danger">{error}</p>}
        {video && enabled && <VideoCard key={video.id} video={video} jobs={state?.jobs ?? []} onDownload={download} />}
        {help}
      </div>
    );
  }
  if (view === "list") {
    return (
      <div>
        <SubHeader title="Download History" onBack={inside ? null : () => setView(null)}>
          <SearchBox label="Search history" value={search} onChange={setSearch} />
        </SubHeader>
        {state && <Downloads jobs={state.jobs} query={search} />}
        {help}
      </div>
    );
  }
  return (
    <div>
      <Header />
      <Group title="Download Any">
        <ToggleRow label="Enable Download Any" checked={enabled} onChange={(on) => updateSettings({ downloadAny: { enabled: on } })} />
        <ToggleRow
          label="Completion Sound"
          description="Play a chime when a download is done."
          checked={settings?.downloadAny?.completionSound ?? true}
          onChange={(completionSound) => updateSettings({ downloadAny: { completionSound } })}
        />
        <Row label="Download Location" description={<span title={state?.folder}>{state?.folder ?? " "}</span>}>
          <Button icon={FolderOpen} onClick={chooseFolder}>
            Change…
          </Button>
        </Row>
      </Group>
      {state && !ready && <SetUp state={state} onSetUp={setUp} />}
      <Group title="Actions">
        <ActionRow label="New Download" onClick={() => setView("new")} />
        <ActionRow label="Download History" onClick={() => setView("list")} />
      </Group>
      <AppShortcuts
        commands={[
          { id: "lummo:downloadany", title: "Open Download Any" },
          { id: "lummo:downloadany/new", title: "New Download" },
          { id: "lummo:downloadany/history", title: "Download History" },
        ]}
      />
      {help}
    </div>
  );
}

/** What the help button at the bottom right tells. */
function Help() {
  const steps = [
    ["Paste a YouTube link", "or open Download Any from Spotlight with a link copied"],
    ["Choose what to save", "the video at any size it has, its sound as an MP3, or its thumbnail"],
    ["Find it in your Download Location", "or open it from Download History"],
  ];
  return (
    <>
      <h2 className="text-[13px] font-semibold text-label">Download Any</h2>
      <p className="mt-1 text-[12px] leading-[16px] text-secondary">Saves YouTube videos, their sound and their thumbnails to your computer.</p>
      <ol className="mt-3 flex flex-col gap-2">
        {steps.map(([what, how], i) => (
          <li key={what} className="flex gap-2 text-[12px] leading-[16px]">
            <span className="shrink-0 text-secondary">{i + 1}.</span>
            <span>
              <span className="text-label">{what}</span>
              <span className="text-secondary">: {how}.</span>
            </span>
          </li>
        ))}
      </ol>
    </>
  );
}
