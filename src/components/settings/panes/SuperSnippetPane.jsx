import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ArrowLeft,
  Bold,
  Braces,
  Calculator,
  Calendar,
  CalendarClock,
  CalendarDays,
  ChevronDown,
  ClipboardPaste,
  Clock,
  Copy,
  CopyPlus,
  EllipsisVertical,
  CornerDownLeft,
  Fingerprint,
  Italic,
  Link,
  Pencil,
  ChevronRight,
  Pin,
  PinOff,
  Plus,
  Scissors,
  Search,
  Strikethrough,
  TextCursor,
  TextCursorInput,
  Trash2,
  Underline,
  X,
} from "lucide-react";
import { Button, Group, Row, Select, ToggleRow } from "../../common/controls";
import { MenuButton } from "../../common/Menu";
import { PANES, PaneIcon } from "../Sidebar";
import { ResultIcon } from "../../spotlight/ResultIcon";
import { PageHelp, UninstallApp } from "../PageMenu";
import { AppShortcuts } from "../CommandGroups";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { useSnippets } from "../../../hooks/useSnippets";
import { api, errorMessage } from "../../../services/tauri";
import { toast } from "../../../stores/toastStore";
import {
  FORMATS,
  KEYWORD_PREFIXES,
  MAX_TEXT,
  PLACEHOLDERS,
  allTags,
  characterCount,
  draftOf,
  formOf,
  insertPlaceholder,
  isChanged,
  matchPlaceholders,
  placeholderTyped,
  problemsOf,
  searchSnippets,
  splitAtCursor,
  startingValues,
} from "../../../utils/snippets";
import { applyLink, linkAt, toggleFormat, trimSelection } from "../../../utils/richText";
import { Formatted, RichText } from "../RichText";
import { cx } from "../../../utils/cx";

const pane = PANES.find((p) => p.id === "supersnippet");
/** The editor's boxes: a thin light gray border, no shadow. */
const INPUT =
  "w-full rounded-[5px] border border-separator-strong bg-surface focus:border-white/35 focus-within:border-white/35 px-2.5 py-[5px] text-[13px] text-label outline-none placeholder:text-tertiary dark:bg-raised";
/** The boxes for a snippet's values in the list, raised like the dropdowns beside them. */
const VALUE_INPUT =
  "w-full rounded-[5px] bg-surface px-2.5 text-[13px] text-label shadow-control outline-none placeholder:text-tertiary dark:bg-raised";
/** The tag filter's button: no background, gray under the pointer. */
const SELECT = "h-[30px] justify-between rounded-[7px] px-2.5 enabled:hover:bg-fill-strong";
/** An installed app's icon in the list of disabled applications and in its menu. */
const APP_ICON = 16;
/** Menu entries' icons by app, so each stays the same component from one render to the next. */
const appIcons = new WeakMap();
/** A menu entry's icon (`Menu` draws it as a component) showing an app's icon as Spotlight does. */
const appIcon = (app) => {
  if (!appIcons.has(app)) {
    appIcons.set(app, function AppIcon() {
      return <ResultIcon icon={app.icon} size={APP_ICON} />;
    });
  }
  return appIcons.get(app);
};
/** The "Insert Placeholder" menu's icons, by placeholder. */
const PLACEHOLDER_ICONS = {
  Date: Calendar,
  Time: Clock,
  "Date and Time": CalendarClock,
  Day: CalendarDays,
  Clipboard: ClipboardPaste,
  Cursor: TextCursor,
  Argument: TextCursorInput,
  Snippet: Scissors,
  UUID: Fingerprint,
  Calculator,
};
/** The Text box's formatting buttons' icons. */
const FORMAT_ICONS = { bold: Bold, italic: Italic, underline: Underline, strikethrough: Strikethrough, link: Link };
/** What the page was doing, kept while other pages are shown. */
let kept = { tag: null, selectedId: null, editing: null, listing: false };

/** Ctrl with a letter (and Shift when `shift`), nothing else. */
const chord = (e, letter, shift = false) =>
  (e.ctrlKey || e.metaKey) && !e.altKey && e.shiftKey === shift && e.key.toLowerCase() === letter;

function Header() {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
      <p className="mt-1 text-[12px] text-secondary">Super snippet provides quick access to short snippet of text, code, etc.</p>
    </div>
  );
}

/** A larger button for the page's main commands, like Download Any's. */
function PageButton({ icon: Icon, children, onClick, tone = "label", busy = false, title }) {
  return (
    <button
      type="button"
      title={title}
      disabled={busy}
      onClick={onClick}
      className={cx(
        "flex h-[30px] shrink-0 items-center gap-1.5 rounded-[7px] px-3 text-[12.5px] font-medium whitespace-nowrap enabled:hover:bg-fill-strong disabled:opacity-45",
        { label: "text-label", accent: "text-accent", danger: "text-danger" }[tone],
      )}
    >
      {Icon && <Icon size={14} strokeWidth={2.25} aria-hidden />}
      {children}
    </button>
  );
}

/** Asks before a snippet is deleted, in a popup over the page; Esc or a click outside keeps it. */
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
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={`Delete ${name}`}
        className="w-[340px] rounded-[10px] border-[0.5px] border-separator-strong bg-raised p-5 shadow-panel"
      >
        <h2 className="text-[14px] font-semibold text-label">Delete “{name}”?</h2>
        <p className="mt-1.5 text-[12.5px] leading-[18px] text-secondary">The snippet and its keyword are removed. This cannot be undone.</p>
        <div className="mt-5 flex justify-end gap-2">
          <button
            ref={cancel}
            type="button"
            onClick={onCancel}
            className="h-[28px] rounded-[6px] bg-fill-strong px-3.5 text-[12.5px] text-label hover:bg-white/[0.16]"
          >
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


function Keyword({ keyword }) {
  return <span className="min-w-0 truncate font-mono text-[12px] text-label">{keyword}</span>;
}

/** Where `{cursor}` leaves the caret. */
function Caret() {
  return <span aria-label="Cursor" title="{cursor}: the cursor is left here" className="mx-px inline-block h-[14px] w-[2px] translate-y-[2px] rounded-full bg-accent" />;
}

/** What a snippet puts in: filled in, with values not typed yet shown as their default or `[name]`. */
function PreviewBox({ preview }) {
  const rendered = preview?.rendered;
  let body = null;
  if (preview?.error) body = <span className="text-tertiary">No preview while the text has a mistake.</span>;
  else if (rendered && rendered.text === "") body = <span className="text-tertiary">Nothing yet.</span>;
  else if (rendered) {
    const [before, after] = splitAtCursor(rendered.text, rendered.cursorFromEnd);
    body = (
      <>
        <Formatted text={before} />
        {rendered.cursorFromEnd != null && <Caret />}
        <Formatted text={after} />
      </>
    );
  }
  return (
    <div
      aria-label="Preview"
      className="lm-rich-text selectable max-h-[220px] min-h-[36px] overflow-y-auto rounded-[5px] border-[0.5px] border-separator bg-bg px-3 py-2 text-[13px] leading-[19px] break-words whitespace-pre-wrap text-label"
    >
      {body}
    </div>
  );
}

/**
 * The snippets, searched and filtered by tag. The one selected shows what it
 * puts in, asks for its values, and has its commands; Enter copies it.
 */
export function Library({ snippets, onNew, onEdit, listing, onListing, inside = false }) {
  const [tag, setTag] = useState(kept.tag);
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState(kept.selectedId);
  const [deleting, setDeleting] = useState(null);
  // values typed for each snippet's arguments, by snippet
  const [typed] = useState({});
  const [preview, setPreview] = useState(null);
  const page = useRef(null);
  const rows = useRef(new Map());
  const scrollToSelected = useRef(true);

  const tags = useMemo(() => allTags(snippets), [snippets]);
  // a tag no snippet has any more filters nothing
  const activeTag = tag && tags.some((t) => t.toLowerCase() === tag.toLowerCase()) ? tag : null;
  const results = useMemo(() => searchSnippets(snippets, query, activeTag), [snippets, query, activeTag]);
  const selected = results.find((s) => s.id === selectedId) ?? results[0] ?? null;
  const typedHere = selected ? typed[selected.id] : undefined;

  useEffect(() => {
    kept = { ...kept, tag: activeTag, selectedId: selected?.id ?? null };
  });

  // the page has the keyboard, for its keys, until something on it is used
  useEffect(() => page.current?.focus({ preventScroll: true }), []);

  useEffect(() => {
    if (!selected) return undefined;
    let live = true;
    const timer = setTimeout(
      () =>
        api
          .previewSnippet(selected.text, selected.name, typedHere ?? null)
          .then((result) => live && setPreview({ id: selected.id, result }))
          .catch(() => {}),
      typedHere ? 120 : 0,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [selected, typedHere]);

  useEffect(() => {
    if (selected && scrollToSelected.current) rows.current.get(selected.id)?.scrollIntoView?.({ block: "nearest" });
    scrollToSelected.current = false;
  }, [selected]);

  const shown = preview && preview.id === selected?.id ? preview.result : null;
  const fields = shown?.rendered?.fields ?? [];
  const values = startingValues(fields, typedHere);
  const select = (id, scroll = false) => {
    scrollToSelected.current = scroll;
    setSelectedId(id);
    setDeleting(null);
  };
  const move = (by) => {
    if (results.length === 0) return;
    const at = Math.max(0, results.indexOf(selected));
    select(results[Math.min(results.length - 1, Math.max(0, at + by))].id, true);
  };

  const act = (call, then) => call.then(then).catch((e) => toast.error(errorMessage(e)));
  const copy = (snippet) => act(api.copySnippet(snippet.id, values), () => toast.success(`Copied “${snippet.name}”`));
  const pin = (snippet) => act(api.pinSnippet(snippet.id, !snippet.pinned));
  const duplicate = (snippet) => act(api.duplicateSnippet(snippet.id), (made) => select(made.id, true));
  const remove = (snippet) => act(api.deleteSnippet(snippet.id), () => setDeleting(null));

  const onKeyDown = (e) => {
    // the page itself, not one of its buttons or fields
    const onPage = e.target === page.current;
    const inField = e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA";
    if (chord(e, "n")) {
      e.preventDefault();
      onNew();
      return;
    }
    if (!selected) return;
    if (chord(e, "e")) {
      e.preventDefault();
      onEdit(selected);
    } else if (chord(e, "d")) {
      e.preventDefault();
      duplicate(selected);
    } else if (chord(e, "p", true)) {
      e.preventDefault();
      pin(selected);
    } else if (onPage && e.key === "Enter" && !e.ctrlKey && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      copy(selected);
    } else if (!inField && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      move(e.key === "ArrowDown" ? 1 : -1);
    }
  };

  return (
    // a click on the list leaves the keyboard here
    <div ref={page} tabIndex={-1} onKeyDown={onKeyDown} className="outline-none">
      {listing && (
        <div className="mb-4 flex items-center gap-2 pt-1">
          {/* opened straight from Spotlight, it has nowhere to go back to */}
          {!inside && (
            <button
              type="button"
              onClick={() => onListing(false)}
              aria-label="Back to Super Snippet"
              title="Back"
              className="flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-secondary hover:bg-fill-strong hover:text-label"
            >
              <ArrowLeft size={16} aria-hidden />
            </button>
          )}
          <h2 className="text-[15px] font-semibold text-label">All Snippets</h2>
          {/* the same box as the editor's fields */}
          <div className="ml-20 flex min-w-0 flex-1 items-center gap-1.5 rounded-[5px] border border-separator-strong bg-surface focus:border-white/35 focus-within:border-white/35 px-2.5 py-[5px] text-secondary dark:bg-raised">
            <Search size={13} aria-hidden className="shrink-0" />
            <input
              aria-label="Search snippets"
              placeholder="Search snippets"
              value={query}
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => {
                setQuery(e.target.value);
                select(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape" && query) {
                  e.preventDefault();
                  e.stopPropagation();
                  setQuery("");
                }
              }}
              className="min-w-0 flex-1 bg-transparent text-[13px] text-label outline-none placeholder:text-tertiary"
            />
            {query && (
              <button type="button" aria-label="Clear search" onClick={() => setQuery("")} className="shrink-0 hover:text-label">
                <X size={13} />
              </button>
            )}
          </div>
          <div className="flex items-center gap-1">
            {tags.length > 0 && (
              <Select
                label="Tag"
                value={activeTag ?? ""}
                options={[{ value: "", label: "All Tags" }, ...tags.map((t) => ({ value: t, label: t }))]}
                onChange={(v) => {
                  setTag(v || null);
                  select(null);
                }}
                buttonClassName={SELECT}
              />
            )}
          </div>
        </div>
      )}
      {deleting && (
        <ConfirmDelete
          name={snippets.find((x) => x.id === deleting)?.name ?? ""}
          onCancel={() => setDeleting(null)}
          onDelete={() => {
            const snippet = snippets.find((x) => x.id === deleting);
            if (snippet) remove(snippet);
            else setDeleting(null);
          }}
        />
      )}
      {listing && snippets.length === 0 && (
        <p className="px-1 py-10 text-center text-[12.5px] text-secondary">No snippets yet. Create one from Super Snippet's Actions.</p>
      )}

      {listing && snippets.length > 0 && (results.length === 0 ? (
        <p className="px-1 py-6 text-center text-[12.5px] text-secondary">{query ? "No snippets match your search." : "No snippets have this tag."}</p>
      ) : (
        <div role="listbox" aria-label="Snippets" className="overflow-hidden rounded-[6px] bg-surface [&>*+*]:border-t-[0.5px] [&>*+*]:border-separator">
          {results.map((s) => {
            const isSelected = s.id === selected?.id;
            return (
              <div
                key={s.id}
                ref={(el) => (el ? rows.current.set(s.id, el) : rows.current.delete(s.id))}
                role="option"
                aria-selected={isSelected}
              >
                <div onClick={() => select(s.id)} onDoubleClick={() => onEdit(s)} className="group flex items-center gap-3 px-3.5 py-2.5 hover:bg-fill">
                  <div className="min-w-0 flex-1">
                    {/* the name on the left, the keyword in the middle, pin and tags on the right */}
                    <div className="grid grid-cols-[minmax(0,1fr)_190px_minmax(0,1fr)] items-center gap-3">
                      <span className="flex min-w-0 items-center gap-2">
                        <PaneIcon icon={pane.icon} size={20} />
                        <span className="min-w-0 truncate text-[13px] text-label">{s.name}</span>
                      </span>
                      {s.keyword ? (
                        // the middle column, the same in every row: each "Keyword:" starts in line
                        <span className="flex min-w-0 items-center gap-1.5">
                          <span className="shrink-0 text-[11.5px] text-secondary">Keyword:</span>
                          <Keyword keyword={s.keyword} />
                        </span>
                      ) : (
                        <span />
                      )}
                      <span className="min-w-0 truncate text-right text-[11px] text-tertiary">{s.tags.map((t) => `#${t}`).join(" ")}</span>
                    </div>
                  </div>
                    <div
                      onClick={(e) => e.stopPropagation()}
                      onDoubleClick={(e) => e.stopPropagation()}
                      className="flex shrink-0 items-center gap-0.5"
                    >
                      <MenuButton
                        label={`More for ${s.name}`}
                        menuLabel={`${s.name} commands`}
                        title="More"
                        align="end"
                        entries={[
                          { icon: Copy, label: "Copy", detail: "Enter", onSelect: () => copy(s) },
                          { icon: Pencil, label: "Edit", detail: "Ctrl+E", onSelect: () => onEdit(s) },
                          { icon: s.pinned ? PinOff : Pin, label: s.pinned ? "Unpin" : "Pin", detail: "Ctrl+Shift+P", onSelect: () => pin(s) },
                          { icon: CopyPlus, label: "Duplicate", detail: "Ctrl+D", onSelect: () => duplicate(s) },
                          { icon: Trash2, label: "Delete", onSelect: () => setDeleting(s.id) },
                        ]}
                        className={(open) =>
                          cx(
                            "flex h-[26px] w-[26px] items-center justify-center rounded-[5px] text-secondary hover:bg-fill-strong hover:text-label",
                            open && "bg-fill-strong text-label",
                          )
                        }
                      >
                        <EllipsisVertical size={16} aria-hidden />
                      </MenuButton>
                    </div>
                </div>
              </div>
            );
          })}
        </div>
      ))}
      {!listing && <Settings />}
      {!listing && (
      <Group title="Actions">
        <button
          type="button"
          onClick={onNew}
          className="flex min-h-[44px] w-full items-center gap-2.5 px-3.5 py-2.5 text-left hover:bg-fill"
        >
          <PaneIcon icon={pane.icon} size={20} />
          <span className="mr-auto min-w-0 truncate text-[13px] text-label">Create Snippet</span>
          <span className="shrink-0 text-[12px] text-secondary">Ctrl+N</span>
        </button>
        <button
          type="button"
          onClick={() => onListing(true)}
          className="flex min-h-[44px] w-full items-center gap-2.5 px-3.5 py-2.5 text-left hover:bg-fill"
        >
          <PaneIcon icon={pane.icon} size={20} />
          <span className="mr-auto min-w-0 truncate text-[13px] text-label">All Snippets</span>
          <ChevronRight size={15} className="shrink-0 text-tertiary" aria-hidden />
        </button>
      </Group>
      )}
      {!listing && (
        <AppShortcuts
          commands={[
            { id: "lummo:supersnippet", title: "Open Super Snippet" },
            { id: "lummo:supersnippet/new", title: "Create Snippet" },
            { id: "lummo:supersnippet/all", title: "All Snippets" },
          ]}
        />
      )}
    </div>
  );
}

/** Super Snippet's switches and the apps it stays out of. */
function Settings() {
  const settings = useSettings();
  const updateSettings = useUpdateSettings();
  const [applications, setApplications] = useState(null);
  const disabledApplications = settings?.superSnippet?.disabledApplications ?? [];
  const applicationsById = useMemo(() => new Map((applications ?? []).map((app) => [app.id, app])), [applications]);
  const availableApplications = (applications ?? []).filter((app) => !disabledApplications.includes(app.id));

  useEffect(() => {
    let live = true;
    api
      .getInstalledApplications()
      .then((found) => live && setApplications(found))
      .catch((e) => live && toast.error(errorMessage(e)));
    return () => {
      live = false;
    };
  }, []);

  return (
    <Group title="Super Snippet">
      <ToggleRow
        label="Enable Super Snippet"
        checked={settings?.superSnippet?.enabled ?? true}
        onChange={(enabled) => updateSettings({ superSnippet: { enabled } })}
      />
      <ToggleRow
        label="Completion Sound"
        description="Play a chime after a snippet is copied or its keyword is replaced."
        checked={settings?.superSnippet?.completionSound ?? true}
        onChange={(completionSound) => updateSettings({ superSnippet: { completionSound } })}
      />
      <Row label="Disabled Applications">
        {availableApplications.length > 0 ? (
          <MenuButton
            label="Add application"
            menuLabel="Installed applications"
            align="end"
            entries={availableApplications.map((app) => ({
              label: app.name,
              icon: appIcon(app),
              onSelect: () => updateSettings({ superSnippet: { disabledApplications: [...disabledApplications, app.id] } }),
            }))}
            className="inline-flex h-[28px] items-center gap-1.5 rounded-[7px] bg-fill-strong px-2.5 text-[12.5px] text-label hover:bg-fill"
          >
            <Plus size={13} aria-hidden />
            Add
          </MenuButton>
        ) : (
          <Button icon={Plus} disabled>
            Add
          </Button>
        )}
      </Row>
      {disabledApplications.map((id) => {
        const app = applicationsById.get(id);
        const name = app?.name ?? id;
        return (
          <div key={id} className="flex items-center gap-2 px-3.5 py-2">
            {app && <ResultIcon icon={app.icon} size={APP_ICON} />}
            <span className="mr-auto min-w-0 truncate text-[12px] text-label">{name}</span>
            <button
              type="button"
              aria-label={`Remove ${name} from disabled applications`}
              title={`Remove ${name}`}
              onClick={() =>
                updateSettings({
                  superSnippet: { disabledApplications: disabledApplications.filter((disabledId) => disabledId !== id) },
                })
              }
              className="shrink-0 rounded-[5px] p-1 text-secondary hover:bg-fill-strong hover:text-label"
            >
              <X size={14} aria-hidden />
            </button>
          </div>
        );
      })}
    </Group>
  );
}

/** A field's warnings. Mistakes are not shown under the fields: Save says them. */
function Problems({ warnings = [] }) {
  if (warnings.length === 0) return null;
  return (
    <div className="mt-1.5 space-y-1 text-[11.5px] leading-[15px]">
      {warnings.map((m) => (
        <p key={m} className="text-warning">
          {m}
        </p>
      ))}
    </div>
  );
}

/** Between the list of placeholders and the "{" it is for, and kept from the window's edges. */
const SUGGEST_GAP = 4;
const SUGGEST_EDGE = 8;

/**
 * The placeholders offered at a "{" typed in the Text box (`at`: where the
 * "{" is drawn on screen), in a layer over the window like a menu: below the
 * "{", or above it when there is more room there. The Text box keeps the
 * focus and the keyboard.
 */
function PlaceholderSuggestions({ id, at, suggestions, active, onHover, onChoose }) {
  const list = useRef(null);
  const [place, setPlace] = useState(null);
  useLayoutEffect(() => {
    const { offsetWidth: width, offsetHeight: height } = list.current;
    const below = window.innerHeight - at.bottom - SUGGEST_GAP - SUGGEST_EDGE;
    const down = height <= below || below >= at.top;
    setPlace({
      left: Math.max(SUGGEST_EDGE, Math.min(at.x, window.innerWidth - width - SUGGEST_EDGE)),
      top: down ? at.bottom + SUGGEST_GAP : at.top - SUGGEST_GAP - height,
    });
  }, [at, suggestions.length]);

  return createPortal(
    <div
      ref={list}
      id={id}
      role="listbox"
      aria-label="Placeholders"
      onMouseDown={(e) => e.preventDefault()}
      style={place ?? { left: 0, top: 0, visibility: "hidden" }}
      className="fixed z-50 w-[280px] rounded-[6px] border-[0.5px] border-separator-strong bg-raised p-1 shadow-panel"
    >
      {suggestions.map((p, i) => {
        const Icon = PLACEHOLDER_ICONS[p.label];
        return (
          <div
            key={p.label}
            id={`${id}-${i}`}
            role="option"
            aria-selected={i === active}
            onMouseEnter={() => onHover(i)}
            onClick={() => onChoose(p)}
            className={cx("flex h-[28px] items-center gap-2 rounded-[4px] px-2 text-[12.5px] whitespace-nowrap text-label", i === active && "bg-fill-strong")}
          >
            <Icon size={14} aria-hidden className="shrink-0 text-secondary" />
            <span className="shrink-0">{p.label}</span>
            <span className="ml-auto min-w-0 truncate pl-3 font-mono text-[11px] text-secondary">{p.insert}</span>
          </div>
        );
      })}
    </div>,
    document.body,
  );
}

/** The space between the selected words and the link box, and kept from the window's edges. */
const LINK_GAP = 6;
const LINK_WIDTH = 300;

/**
 * The address of a link, asked for just below the selected words: Enter
 * makes them a link, Esc leaves them as they were. A link already there can
 * be changed or taken away.
 */
function LinkPrompt({ at, href, onApply, onRemove, onClose }) {
  const [typed, setTyped] = useState(href);
  const box = useRef(null);
  const input = useRef(null);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);
  useEffect(() => {
    const onPress = (e) => !box.current?.contains(e.target) && onClose();
    document.addEventListener("pointerdown", onPress);
    return () => document.removeEventListener("pointerdown", onPress);
  }, [onClose]);
  const left = Math.max(8, Math.min(at.left, window.innerWidth - LINK_WIDTH - 8));
  const below = at.bottom + LINK_GAP + 40 < window.innerHeight;
  return createPortal(
    <div
      ref={box}
      role="dialog"
      aria-label="Link"
      style={{ left, width: LINK_WIDTH, ...(below ? { top: at.bottom + LINK_GAP } : { bottom: window.innerHeight - at.top + LINK_GAP }) }}
      className="fixed z-50 flex items-center gap-1.5 rounded-[8px] border-[0.5px] border-separator-strong bg-raised p-1.5 shadow-panel"
    >
      <Link size={13} aria-hidden className="ml-1 shrink-0 text-secondary" />
      <input
        ref={input}
        aria-label="Link address"
        placeholder="Paste or type a link"
        value={typed}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => setTyped(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            e.stopPropagation();
            onApply(typed);
          } else if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            onClose();
          }
        }}
        className="h-[26px] min-w-0 flex-1 bg-transparent text-[12.5px] text-label outline-none placeholder:text-tertiary"
      />
      {onRemove && (
        <button type="button" onClick={onRemove} className="h-[26px] shrink-0 rounded-[5px] px-2 text-[12px] text-danger hover:bg-fill-strong">
          Remove
        </button>
      )}
      <button
        type="button"
        aria-label={href ? "Update link" : "Add link"}
        title="Enter"
        onClick={() => onApply(typed)}
        className="flex h-[26px] w-[26px] shrink-0 items-center justify-center rounded-[5px] text-secondary hover:text-label"
      >
        <CornerDownLeft size={15} aria-hidden />
      </button>
    </div>,
    document.body,
  );
}

/** Writing a snippet: a new one (`original` none) or a change to one. */
/**
 * `compact` is Spotlight's own: no Preview, a shorter Text box and a snippet
 * icon in place of the way back. `onError` says what went wrong where there
 * are no toasts (Spotlight).
 */
export function Editor({ editing, onChange, onDone, compact = false, onError = (message) => toast.error(message) }) {
  const { original, form } = editing;
  const id = original?.id ?? null;
  const ids = { name: useId(), keyword: useId(), text: useId() };
  const fieldRefs = { name: useRef(null), keyword: useRef(null), text: useRef(null) };
  const [check, setCheck] = useState(null);
  const [preview, setPreview] = useState(null);
  const [saving, setSaving] = useState(false);
  const [leaving, setLeaving] = useState(false);

  // checked and previewed a moment after each change
  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      api
        .checkSnippet(draftOf(form, id))
        .then((c) => live && setCheck(c))
        .catch(() => {});
      api
        .previewSnippet(form.text, form.name.trim() || null, null)
        .then((p) => live && setPreview(p))
        .catch(() => {});
    }, 180);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [form, id]);

  const set = (key, value) => {
    setLeaving(false);
    onChange({ ...editing, form: { ...form, [key]: value } });
  };
  const warnings = (field) => problemsOf(check, field).warnings;

  const save = () => {
    if (saving) return;
    setSaving(true);
    const draft = draftOf(form, id);
    api
      .checkSnippet(draft)
      .then((fresh) => {
        setCheck(fresh);
        const wrong = fresh.errors[0];
        if (wrong) {
          onError(wrong.message);
          fieldRefs[wrong.field]?.current?.focus();
          return null;
        }
        return api.saveSnippet(draft).then((saved) => onDone(saved));
      })
      .catch((e) => onError(errorMessage(e)))
      .finally(() => setSaving(false));
  };
  const leave = () => (isChanged(form, original) ? setLeaving(true) : onDone(null));

  // the Text box given `text`, with `selection` (Markdown offsets) selected in it
  const replace = ({ text, selection }) => {
    fieldRefs.text.current.setValue(text, selection);
    setCaret(selection[1]);
    set("text", text);
  };
  // the Text box changed by `change` (from its text and selection)
  const edit = (change) => replace(change(form.text, ...fieldRefs.text.current.selection()));
  const insert = (placeholder) => edit((text, start, end) => insertPlaceholder(text, start, end, placeholder));

  // a link is made of selected words: its address is asked for beside them
  const [hasSelection, setHasSelection] = useState(false);
  // the formatting of the words at the caret, which its buttons show
  const [activeFormats, setActiveFormats] = useState(() => new Set());
  const [linking, setLinking] = useState(null);
  const openLink = () => {
    const box = fieldRefs.text.current;
    const [start, end] = trimSelection(form.text, ...box.selection());
    const href = linkAt(form.text, start, end);
    if (start === end && !href) return;
    setSuggest(null);
    setLinking({ start, end, href, rect: box.selectionRect() });
  };
  // the formatting of the selected words, or of the word at the caret, on or off
  const format = (f) => {
    if (f.id === "link") return openLink();
    const [start, end] = fieldRefs.text.current.selection();
    const changed = toggleFormat(form.text, ...trimSelection(form.text, start, end), f.id);
    if (changed) replace(changed);
  };

  // the placeholders offered once a "{" is typed: where it is and where it is drawn
  const [suggest, setSuggest] = useState(null);
  const [caret, setCaret] = useState(0);
  const [active, setActive] = useState(0);
  const typed = suggest ? placeholderTyped(form.text, suggest.start, caret) : null;
  const suggestions = typed == null ? [] : matchPlaceholders(typed);
  const suggesting = suggestions.length > 0;
  const chosen = Math.min(active, suggestions.length - 1);

  // put away once the caret has left the word after the "{"
  useEffect(() => {
    if (suggest && typed == null) setSuggest(null);
  }, [suggest, typed]);

  // the list stays where it was put, so it goes when the page or the box scrolls
  useEffect(() => {
    if (!suggest) return undefined;
    const close = () => setSuggest(null);
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
    };
  }, [suggest]);

  const onTextChange = (text, { caret: at, charRect }) => {
    // a "{" just typed opens the list at it
    if (text.length === form.text.length + 1 && text[at - 1] === "{" && charRect) {
      setSuggest({ start: at - 1, at: { x: charRect.left, top: charRect.top, bottom: charRect.bottom } });
    }
    setActive(0);
    setCaret(at);
    set("text", text);
  };
  // the "{" and what was typed after it become the placeholder
  const choose = (placeholder) => {
    const { start } = suggest;
    setSuggest(null);
    edit((text, _from, end) => insertPlaceholder(text, start, end, placeholder.insert));
  };

  const onTextKeyDown = (e) => {
    if (suggesting && !e.ctrlKey && !e.altKey && !e.metaKey) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const n = suggestions.length;
        setActive((chosen + (e.key === "ArrowDown" ? 1 : -1) + n) % n);
        return;
      }
      if ((e.key === "Enter" || e.key === "Tab") && !e.shiftKey) {
        e.preventDefault();
        choose(suggestions[chosen]);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        setSuggest(null);
        return;
      }
    }
    const f = FORMATS.find((x) => chord(e, x.key, !!x.shift));
    if (f) {
      e.preventDefault();
      format(f);
    }
  };

  const onKeyDown = (e) => {
    if (chord(e, "s") || (e.key === "Enter" && (e.ctrlKey || e.metaKey))) {
      e.preventDefault();
      save();
    } else if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      if (leaving) setLeaving(false);
      else leave();
    }
  };

  const count = characterCount(form.text);
  return (
    <div onKeyDown={onKeyDown} className="pt-1">
      <div className={cx("flex items-center gap-2", compact ? "mb-4" : "mb-6")}>
        {compact ? (
          <PaneIcon icon={pane.icon} size={22} />
        ) : (
          <button
            type="button"
            onClick={leave}
            aria-label="Back to Super Snippet"
            title="Back"
            className="flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-secondary hover:bg-fill-strong hover:text-label"
          >
            <ArrowLeft size={16} aria-hidden />
          </button>
        )}
        <h2 className="text-[15px] font-semibold text-label">{original ? "Edit Snippet" : "New Snippet"}</h2>
        <div className="ml-auto flex items-center gap-1">
          {leaving ? (
            <>
              <span className="mr-1 text-[12px] text-secondary">Discard your changes?</span>
              <PageButton onClick={() => setLeaving(false)}>Keep Editing</PageButton>
              <PageButton tone="danger" onClick={() => onDone(null)}>
                Discard
              </PageButton>
            </>
          ) : (
            <>
              <PageButton onClick={leave} title="Esc">
                Cancel
              </PageButton>
              <PageButton tone="accent" busy={saving} onClick={save} title="Ctrl+S">
                Save
              </PageButton>
            </>
          )}
        </div>
      </div>

      <div className="mb-4">
        <label htmlFor={ids.name} className="mb-1.5 block text-[12px] text-secondary">
          Name
        </label>
        <input
          id={ids.name}
          ref={fieldRefs.name}
          autoFocus
          value={form.name}
          onChange={(e) => set("name", e.target.value)}
          spellCheck={false}
          autoComplete="off"
          className={INPUT}
        />
        <Problems warnings={warnings("name")} />
      </div>

      <div className="mb-4">
        <label htmlFor={ids.keyword} className="mb-1.5 block text-[12px] text-secondary">
          Keyword
        </label>
        {/* a keyword starts with the character picked before the box ("/" unless another
            is picked); a click elsewhere in the box goes to the text */}
        <div onClick={() => fieldRefs.keyword.current?.focus()} className={cx(INPUT, "flex cursor-text items-center")}>
          {/* a little space after it, so the keyword does not run into it */}
          <span onClick={(e) => e.stopPropagation()} className="mr-1.5 flex shrink-0 items-center border-r-[0.5px] border-separator-strong pr-1.5">
            <Select
              value={form.prefix}
              options={KEYWORD_PREFIXES.map((p) => ({ value: p, label: p }))}
              onChange={(p) => set("prefix", p)}
              label="Keyword starts with"
              buttonClassName="h-[18px] font-mono"
            />
          </span>
          <input
            id={ids.keyword}
            ref={fieldRefs.keyword}
            value={form.keyword}
            onChange={(e) => set("keyword", e.target.value)}
            aria-describedby={`${ids.keyword}-prefix`}
            spellCheck={false}
            autoComplete="off"
            className="min-w-0 flex-1 bg-transparent text-[13px] text-label outline-none"
          />
          <span id={`${ids.keyword}-prefix`} className="sr-only">
            Starts with {form.prefix}
          </span>
        </div>
        <p className="mt-1 text-[11.5px] leading-[15px] text-tertiary">
          Gmail and some other apps open a menu of their own when you type /. Start keywords with ; or ~ to keep out of their way.
        </p>
        <Problems warnings={warnings("keyword")} />
      </div>

      <div className="mb-4">
        <div className="mb-1.5 flex items-center gap-2">
          <label id={`${ids.text}-label`} onClick={() => fieldRefs.text.current?.focus()} className="text-[12px] text-secondary">
            Text
          </label>
          <span className={cx("ml-auto text-[11px] tabular-nums", count > MAX_TEXT ? "text-danger" : "text-tertiary")}>
            {count.toLocaleString("en-US")} / {MAX_TEXT.toLocaleString("en-US")}
          </span>
        </div>
        <div className="overflow-hidden rounded-[5px] border border-separator-strong bg-surface focus:border-white/35 focus-within:border-white/35 dark:bg-raised">
          <RichText
            id={ids.text}
            ref={fieldRefs.text}
            value={form.text}
            onChange={onTextChange}
            onKeyDown={onTextKeyDown}
            onCaret={(start, end, formats) => {
              setCaret(end);
              setHasSelection(start !== end);
              setActiveFormats(formats);
            }}
            onBlur={() => {
              setSuggest(null);
              setHasSelection(false);
              setActiveFormats(new Set());
            }}
            aria-labelledby={`${ids.text}-label`}
            aria-autocomplete="list"
            aria-expanded={suggesting}
            aria-controls={suggesting ? `${ids.text}-placeholders` : undefined}
            aria-activedescendant={suggesting ? `${ids.text}-placeholders-${chosen}` : undefined}
            className={cx(
              "lm-rich-text block w-full cursor-text resize-y overflow-y-auto bg-transparent px-2.5 py-[5px] text-[13px] leading-[19px] break-words whitespace-pre-wrap text-label outline-none",
              compact ? "h-[120px] min-h-[80px]" : "h-[190px] min-h-[150px]",
            )}
          />
          <div role="toolbar" aria-label="Formatting" aria-controls={ids.text} className="flex items-center gap-0.5 border-t border-separator px-1 py-1">
            {FORMATS.map((f) => {
              const Icon = FORMAT_ICONS[f.id];
              const on = activeFormats.has(f.id);
              // a link needs words to be made of, unless the caret is in one
              const off = f.id === "link" && !hasSelection && !on;
              return (
                <button
                  key={f.id}
                  type="button"
                  aria-label={f.label}
                  aria-pressed={on}
                  title={off ? "Select words to make them a link" : `${f.label} (${f.keys})`}
                  disabled={off}
                  // the Text box keeps its selection
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => format(f)}
                  className={cx(
                    "flex h-[24px] w-[24px] items-center justify-center rounded-[4px] disabled:opacity-35",
                    on ? "bg-accent/20 text-accent" : "text-secondary enabled:hover:bg-fill-strong enabled:hover:text-label",
                  )}
                >
                  <Icon size={14} aria-hidden />
                </button>
              );
            })}
            <span aria-hidden className="mx-1 h-[16px] w-px bg-separator-strong" />
            <MenuButton
              label="Insert Placeholder"
              entries={PLACEHOLDERS.map((p) => ({
                icon: PLACEHOLDER_ICONS[p.label],
                label: p.label,
                detail: p.insert,
                code: true,
                onSelect: () => insert(p.insert),
              }))}
              className={(open) =>
                cx("flex h-[24px] items-center gap-1 rounded-[4px] px-1.5 text-[12px] text-accent hover:bg-fill-strong", open && "bg-fill-strong")
              }
            >
              <Braces size={12} aria-hidden />
              Insert Placeholder
              <ChevronDown size={12} aria-hidden />
            </MenuButton>
          </div>
        </div>
        {suggesting && (
          <PlaceholderSuggestions
            id={`${ids.text}-placeholders`}
            at={suggest.at}
            suggestions={suggestions}
            active={chosen}
            onHover={setActive}
            onChoose={choose}
          />
        )}
        {linking && (
          <LinkPrompt
            at={linking.rect}
            href={linking.href ?? ""}
            onApply={(typed) => {
              setLinking(null);
              const changed = applyLink(form.text, linking.start, linking.end, typed);
              if (changed) replace(changed);
              else fieldRefs.text.current?.focus();
            }}
            onRemove={
              linking.href
                ? () => {
                    setLinking(null);
                    replace(applyLink(form.text, linking.start, linking.end, ""));
                  }
                : null
            }
            onClose={() => {
              setLinking(null);
              fieldRefs.text.current?.focus();
            }}
          />
        )}
        <Problems warnings={warnings("text")} />
      </div>

      {!compact && (
        <>
          <div className="mb-1.5 text-[12px] text-secondary">Preview</div>
          <PreviewBox preview={preview} />
        </>
      )}
    </div>
  );
}

/** The help card's keys, as plain text like the Create Snippet row's. */
const HELP = [
  {
    title: "Snippets",
    keys: [
      ["New Snippet", "Ctrl+N"],
      ["Copy", "Enter"],
      ["Edit", "Ctrl+E"],
      ["Duplicate", "Ctrl+D"],
      ["Pin or Unpin", "Ctrl+Shift+P"],
    ],
  },
  {
    title: "Writing a Snippet",
    keys: [["Placeholders", "Type {"], ...FORMATS.map((f) => [f.label, f.keys]), ["Save", "Ctrl+S"], ["Back", "Esc"]],
  },
];

/** What the help button at the bottom right tells. */
function Help() {
  return (
    <>
      <h2 className="text-[13px] font-semibold text-label">Super Snippet</h2>
      <p className="mt-1 text-[12px] leading-[16px] text-secondary">
        Keep text you use often, and copy it filled in with the date, the clipboard and values you type.
      </p>
      {HELP.map((part) => (
        <section key={part.title} className="mt-3">
          <h3 className="mb-1 text-[11.5px] font-medium text-secondary">{part.title}</h3>
          <dl>
            {part.keys.map(([what, keys]) => (
              <div key={what} className="flex h-[22px] items-center justify-between gap-3 text-[12px]">
                <dt className="text-label">{what}</dt>
                <dd className="text-secondary">{keys}</dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </>
  );
}

/** Super Snippet: text kept to be put in quickly, filled in with dates, the clipboard and values asked for. */
export default function SuperSnippetPane({ openAt = null }) {
  const snippets = useSnippets();
  const [editing, setEditingNow] = useState(kept.editing);
  const [listing, setListingNow] = useState(kept.listing);
  const setListing = (next) => {
    kept = { ...kept, listing: next };
    setListingNow(next);
  };

  const setEditing = (next) => {
    kept = { ...kept, editing: next };
    setEditingNow(next);
  };
  const startNew = () => setEditing({ original: null, form: formOf(null) });
  // a page asked for by a hotkey or an alias: Create Snippet or All Snippets
  useEffect(() => {
    if (openAt?.view === "new") startNew();
    else if (openAt?.view === "all") {
      setEditing(null);
      setListing(true);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new request
  }, [openAt?.at]);
  const edit = (snippet) => setEditing({ original: snippet, form: formOf(snippet) });
  // back to the list, with a snippet just saved shown and selected
  const done = (saved) => {
    // a snippet just saved is shown, selected, in the list
    if (saved) {
      kept = { ...kept, tag: null, selectedId: saved.id };
      setListing(true);
    }
    setEditing(null);
  };

  return (
    <div>
      {editing ? (
        <Editor editing={editing} onChange={setEditing} onDone={done} />
      ) : (
        <>
          {!listing && <Header />}
          {snippets && <Library snippets={snippets} onNew={startNew} onEdit={edit} listing={listing} onListing={setListing} />}
        </>
      )}
      <UninstallApp
        app="supersnippet"
        name="Super Snippet"
        erase="your snippets"
        onErase={async () => {
          const all = await api.getSnippets().catch(() => []);
          await Promise.all(all.map((snippet) => api.deleteSnippet(snippet.id).catch(() => {})));
        }}
      />
      <PageHelp label="Super Snippet Help">
        <Help />
      </PageHelp>
    </div>
  );
}
