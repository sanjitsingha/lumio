import { useEffect, useRef, useState } from "react";
import { CircleHelp, Download, Folder, FolderOpen, LoaderCircle, Play, Search, X } from "lucide-react";
import { Button, Group, Select } from "../../common/controls";
import { PANES, PaneIcon } from "../Sidebar";
import { PageMenu } from "../PageMenu";
import { useDownloadAny } from "../../../hooks/useDownloadAny";
import { api, errorMessage } from "../../../services/tauri";
import { EVENTS, subscribe } from "../../../services/events";
import { toast } from "../../../stores/toastStore";
import { choiceGroups, choiceSize, durationName, shortName, jobLine, looksLikeYouTube, setupLine, setupSize } from "../../../utils/downloadAny";
import { cx } from "../../../utils/cx";

const pane = PANES.find((p) => p.id === "downloadany");
const FIELD =
  "h-[34px] rounded-none border-b border-separator-strong bg-transparent text-[13px] text-label outline-none placeholder:text-tertiary focus:border-accent";
/** The dropdowns' buttons: no background, gray under the pointer (not when there is only one choice). */
const SELECT = "h-[26px] justify-between rounded-[5px] px-2.5 enabled:hover:bg-fill-strong";
/** The link and the video found for it, kept while other pages are shown. */
let kept = { link: "", video: null };

function Header() {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
    </div>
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
        className={cx(FIELD, "min-w-0 flex-1 px-1", disabled && "opacity-40")}
      />
      <button
        type="submit"
        disabled={disabled || busy || !link.trim()}
        className="flex h-[34px] shrink-0 items-center gap-1.5 rounded-[7px] px-4 text-[12.5px] font-medium whitespace-nowrap text-label enabled:hover:bg-fill-strong disabled:opacity-45"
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
  const going =
    choice && jobs.some((j) => j.state === "running" && j.videoId === video.id && j.kind === choice.kind && j.label === choice.label);
  const about = [video.channel, durationName(video.duration)].filter(Boolean).join(" · ");
  return (
    <>
      <section aria-label="Video" className="mb-3 flex gap-3.5 rounded-[6px] bg-surface p-3">
        {video.preview ? (
          <img src={video.preview} alt="" draggable={false} className="h-[90px] w-[160px] shrink-0 rounded-[4px] object-cover" />
        ) : (
          <div className="h-[90px] w-[160px] shrink-0 rounded-[4px] bg-fill" />
        )}
        <div className="min-w-0 flex-1 py-0.5">
          <div className="selectable line-clamp-3 text-[14px] leading-[19px] font-semibold break-words text-label">{video.title}</div>
          {about && <div className="mt-1 text-[12px] text-secondary">{about}</div>}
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
            disabled={going}
            onClick={() => onDownload(choice)}
            className="flex h-[30px] shrink-0 items-center gap-1.5 rounded-[7px] px-3 text-[12.5px] font-medium whitespace-nowrap text-label enabled:hover:bg-fill-strong disabled:opacity-45"
          >
            {going ? "Downloading" : "Download"}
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

function JobRow({ job }) {
  const act = (call) => call(job.id).catch((e) => toast.error(errorMessage(e)));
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
    </div>
  );
}

function Downloads({ jobs }) {
  if (jobs.length === 0) return null;
  const anyFinished = jobs.some((j) => j.state !== "running");
  return (
    <section className="mb-5">
      <div className="mb-1.5 flex items-center justify-between px-1">
        <h3 className="text-[12px] text-secondary">Downloads</h3>
        {anyFinished && (
          <Button variant="plain" onClick={() => api.clearDownload(null).catch(() => {})}>
            Clear List
          </Button>
        )}
      </div>
      <div className="overflow-hidden rounded-[6px] bg-surface [&>*+*]:border-t-[0.5px] [&>*+*]:border-separator">
        {jobs.map((job) => (
          <JobRow key={job.id} job={job} />
        ))}
      </div>
    </section>
  );
}

/** Download Any: a YouTube video at any size it has, its sound as an MP3, or its thumbnail. */
export default function DownloadAnyPane() {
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
        kept = { link: text, video: found };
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
      kept = { link: taken, video: null };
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
  return (
    <div>
      <Header />
      {state && !ready && <SetUp state={state} onSetUp={setUp} />}
      <LinkForm link={link} onLink={onLink} onLookUp={lookUp} busy={busy} disabled={!ready} />
      {error && <p className="-mt-3 mb-5 px-1 text-[12px] leading-[16px] text-danger">{error}</p>}
      {video && <VideoCard key={video.id} video={video} jobs={state?.jobs ?? []} onDownload={download} />}
      {state && <Downloads jobs={state.jobs} />}
      <PageMenu
        label="Download Any"
        entries={[
          { icon: Folder, label: "Download Location", detail: state?.folderName, title: state?.folder, onSelect: chooseFolder },
          // not linked to anything yet
          { icon: CircleHelp, label: "Docs", onSelect: () => {} },
        ]}
      />
    </div>
  );
}
