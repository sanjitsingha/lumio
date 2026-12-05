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
  Fingerprint,
  Italic,
  Link,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Scissors,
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
import { PageHelp } from "../PageMenu";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { useSnippets } from "../../../hooks/useSnippets";
import { api, errorMessage } from "../../../services/tauri";
import { toast } from "../../../stores/toastStore";
import {
  FORMATS,
  KEYWORD_PREFIX,
  MAX_TEXT,
  PLACEHOLDERS,
  allTags,
  applyFormat,
  characterCount,
  draftOf,
  firstLine,
  formOf,
  insertPlaceholder,
  isChanged,
  matchPlaceholders,
  placeholderTyped,
  problemsOf,
  searchSnippets,
  snippetCount,
  splitAtCursor,
  startingValues,
} from "../../../utils/snippets";
import { caretPoint } from "../../../utils/caret";
import { cx } from "../../../utils/cx";

const pane = PANES.find((p) => p.id === "supersnippet");
/** The editor's boxes: a thin light gray border, no shadow. */
const INPUT =
  "w-full rounded-[5px] border border-separator-strong bg-surface px-2.5 py-[5px] text-[13px] text-label outline-none placeholder:text-tertiary dark:bg-raised";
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
let kept = { tag: null, selectedId: null, editing: null };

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

function Keyword({ keyword }) {
  return <span className="shrink-0 rounded-[4px] bg-fill-strong px-1.5 py-px font-mono text-[11px] text-label">{keyword}</span>;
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
        {before}
        {rendered.cursorFromEnd != null && <Caret />}
        {after}
      </>
    );
  }
  return (
    <div
      aria-label="Preview"
      className="selectable max-h-[220px] min-h-[36px] overflow-y-auto rounded-[5px] border-[0.5px] border-separator bg-bg px-3 py-2 text-[13px] leading-[19px] break-words whitespace-pre-wrap text-label"
    >
      {body}
    </div>
  );
}

/** The values a snippet asks for: a box each, or a dropdown for one with choices. */
function ArgumentFields({ fields, values, onChange, onEnter }) {
  return (
    <div className="mt-2.5 grid grid-cols-3 gap-2.5">
      {fields.map((field) => (
        <label key={field.key} className="min-w-0">
          <span className="mb-1 block truncate text-[11.5px] text-secondary">{field.label}</span>
          {field.options.length > 0 ? (
            <Select
              label={field.label}
              value={values[field.key]}
              options={field.options.map((o) => ({ value: o, label: o }))}
              onChange={(v) => onChange(field.key, v)}
              buttonClassName="h-[28px] w-full justify-between rounded-[5px] bg-surface px-2.5 shadow-control dark:bg-raised"
            />
          ) : (
            <input
              value={values[field.key] ?? ""}
              onChange={(e) => onChange(field.key, e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.ctrlKey && !e.shiftKey && !e.altKey) {
                  e.preventDefault();
                  onEnter();
                }
              }}
              spellCheck={false}
              autoComplete="off"
              className={cx(VALUE_INPUT, "h-[28px] text-[12.5px]")}
            />
          )}
        </label>
      ))}
    </div>
  );
}

/**
 * The snippets, searched and filtered by tag. The one selected shows what it
 * puts in, asks for its values, and has its commands; Enter copies it.
 */
function Library({ snippets, onNew, onEdit }) {
  const settings = useSettings();
  const updateSettings = useUpdateSettings();
  const [applications, setApplications] = useState(null);
  const [tag, setTag] = useState(kept.tag);
  const [selectedId, setSelectedId] = useState(kept.selectedId);
  const [deleting, setDeleting] = useState(null);
  // values typed for each snippet's arguments, by snippet
  const [typed, setTyped] = useState({});
  const [preview, setPreview] = useState(null);
  const page = useRef(null);
  const rows = useRef(new Map());
  const scrollToSelected = useRef(true);

  const tags = useMemo(() => allTags(snippets), [snippets]);
  // a tag no snippet has any more filters nothing
  const activeTag = tag && tags.some((t) => t.toLowerCase() === tag.toLowerCase()) ? tag : null;
  const results = useMemo(() => searchSnippets(snippets, "", activeTag), [snippets, activeTag]);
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
      {tags.length > 0 && (
        <div className="mb-4 flex justify-end">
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
        </div>
      )}

      {snippets.length > 0 && (results.length === 0 ? (
        <p className="px-1 py-6 text-center text-[12.5px] text-secondary">No snippets have this tag.</p>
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
                className={cx(isSelected && "bg-fill")}
              >
                <div onClick={() => select(s.id)} onDoubleClick={() => onEdit(s)} className={cx("px-3.5 py-2.5", !isSelected && "hover:bg-fill")}>
                  <div className="flex items-center gap-2">
                    <span className="min-w-0 truncate text-[13px] text-label">{s.name}</span>
                    {s.keyword && <Keyword keyword={s.keyword} />}
                    {s.pinned && <Pin size={12} aria-label="Pinned" className="shrink-0 text-secondary" />}
                    {s.tags.length > 0 && (
                      <span className="ml-auto max-w-[45%] shrink-0 truncate pl-3 text-[11px] text-tertiary">{s.tags.map((t) => `#${t}`).join(" ")}</span>
                    )}
                  </div>
                  <div className="mt-0.5 truncate text-[11.5px] text-secondary">{firstLine(s.text) || " "}</div>
                </div>
                {isSelected && (
                  <div className="px-3.5 pb-3">
                    <PreviewBox preview={shown} />
                    {fields.length > 0 && (
                      <ArgumentFields
                        fields={fields}
                        values={values}
                        onChange={(key, value) => setTyped((t) => ({ ...t, [s.id]: { ...values, [key]: value } }))}
                        onEnter={() => copy(s)}
                      />
                    )}
                    {deleting === s.id ? (
                      <div className="mt-2.5 flex items-center gap-1">
                        <span className="mr-auto min-w-0 truncate text-[12px] text-label">Delete “{s.name}”?</span>
                        <Button onClick={() => setDeleting(null)}>Cancel</Button>
                        <Button variant="destructive" icon={Trash2} onClick={() => remove(s)}>
                          Delete
                        </Button>
                      </div>
                    ) : (
                      <div className="mt-2.5 flex items-center gap-1">
                        <span className="mr-auto">
                          <Button variant="destructive" icon={Trash2} onClick={() => setDeleting(s.id)}>
                            Delete
                          </Button>
                        </span>
                        <Button icon={CopyPlus} onClick={() => duplicate(s)} title="Ctrl+D">
                          Duplicate
                        </Button>
                        <Button icon={s.pinned ? PinOff : Pin} onClick={() => pin(s)} title="Ctrl+Shift+P">
                          {s.pinned ? "Unpin" : "Pin"}
                        </Button>
                        <Button icon={Pencil} onClick={() => onEdit(s)} title="Ctrl+E">
                          Edit
                        </Button>
                        <Button variant="primary" icon={Copy} onClick={() => copy(s)} title="Enter">
                          Copy
                        </Button>
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      ))}
      {snippets.length > 0 && <p className="mt-2 px-1 text-[11.5px] text-tertiary">{snippetCount(snippets.length)}</p>}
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
      </Group>
    </div>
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

/** Writing a snippet: a new one (`original` none) or a change to one. */
function Editor({ editing, onChange, onDone }) {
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
          toast.error(wrong.message);
          fieldRefs[wrong.field]?.current?.focus();
          return null;
        }
        return api.saveSnippet(draft).then((saved) => onDone(saved));
      })
      .catch((e) => toast.error(errorMessage(e)))
      .finally(() => setSaving(false));
  };
  const leave = () => (isChanged(form, original) ? setLeaving(true) : onDone(null));

  // the Text box changed by `change` (from its text and selection), with the selection it gives
  const edit = (change) => {
    const area = fieldRefs.text.current;
    const { text, selection } = change(form.text, area.selectionStart, area.selectionEnd);
    set("text", text);
    requestAnimationFrame(() => {
      area.focus();
      area.setSelectionRange(...selection);
    });
  };
  const insert = (placeholder) => edit((text, start, end) => insertPlaceholder(text, start, end, placeholder));
  const format = (f) => edit((text, start, end) => applyFormat(text, start, end, f));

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

  const onTextChange = (e) => {
    const area = e.target;
    const at = area.selectionStart;
    // a "{" just typed opens the list at it
    if (area.value.length === form.text.length + 1 && area.value[at - 1] === "{" && area.selectionEnd === at) {
      const point = caretPoint(area, at - 1);
      const box = area.getBoundingClientRect();
      const top = box.top + point.top;
      setSuggest({ start: at - 1, at: { x: box.left + point.left, top, bottom: top + point.height } });
    }
    setActive(0);
    setCaret(at);
    set("text", area.value);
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
      <div className="mb-6 flex items-center gap-2">
        <button
          type="button"
          onClick={leave}
          aria-label="Back to Super Snippet"
          title="Back"
          className="flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-secondary hover:bg-fill-strong hover:text-label"
        >
          <ArrowLeft size={16} aria-hidden />
        </button>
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
        {/* every keyword starts with the "/" before the box; a click on it goes to the box */}
        <div onClick={() => fieldRefs.keyword.current?.focus()} className={cx(INPUT, "flex cursor-text items-center")}>
          <span aria-hidden className="shrink-0 text-secondary">
            {KEYWORD_PREFIX}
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
            Starts with {KEYWORD_PREFIX}
          </span>
        </div>
        <Problems warnings={warnings("keyword")} />
      </div>

      <div className="mb-4">
        <div className="mb-1.5 flex items-center gap-2">
          <label htmlFor={ids.text} className="text-[12px] text-secondary">
            Text
          </label>
          <span className={cx("ml-auto text-[11px] tabular-nums", count > MAX_TEXT ? "text-danger" : "text-tertiary")}>
            {count.toLocaleString("en-US")} / {MAX_TEXT.toLocaleString("en-US")}
          </span>
        </div>
        <div className="overflow-hidden rounded-[5px] border border-separator-strong bg-surface dark:bg-raised">
          <textarea
            id={ids.text}
            ref={fieldRefs.text}
            value={form.text}
            onChange={onTextChange}
            onKeyDown={onTextKeyDown}
            onSelect={(e) => setCaret(e.target.selectionStart)}
            onBlur={() => setSuggest(null)}
            aria-autocomplete="list"
            aria-expanded={suggesting}
            aria-controls={suggesting ? `${ids.text}-placeholders` : undefined}
            aria-activedescendant={suggesting ? `${ids.text}-placeholders-${chosen}` : undefined}
            rows={9}
            spellCheck={false}
            className="block min-h-[150px] w-full resize-y bg-transparent px-2.5 py-[5px] text-[13px] leading-[19px] text-label outline-none placeholder:text-tertiary"
          />
          <div role="toolbar" aria-label="Formatting" aria-controls={ids.text} className="flex items-center gap-0.5 border-t border-separator px-1 py-1">
            {FORMATS.map((f) => {
              const Icon = FORMAT_ICONS[f.id];
              return (
                <button
                  key={f.id}
                  type="button"
                  aria-label={f.label}
                  title={`${f.label} (${f.keys})`}
                  // the Text box keeps its selection
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => format(f)}
                  className="flex h-[24px] w-[24px] items-center justify-center rounded-[4px] text-secondary hover:bg-fill-strong hover:text-label"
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
        <Problems warnings={warnings("text")} />
      </div>

      <div className="mb-1.5 text-[12px] text-secondary">Preview</div>
      <PreviewBox preview={preview} />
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
export default function SuperSnippetPane() {
  const snippets = useSnippets();
  const [editing, setEditingNow] = useState(kept.editing);

  const setEditing = (next) => {
    kept = { ...kept, editing: next };
    setEditingNow(next);
  };
  const startNew = () => setEditing({ original: null, form: formOf(null) });
  const edit = (snippet) => setEditing({ original: snippet, form: formOf(snippet) });
  // back to the list, with a snippet just saved shown and selected
  const done = (saved) => {
    if (saved) kept = { ...kept, tag: null, selectedId: saved.id };
    setEditing(null);
  };

  return (
    <div>
      {editing ? (
        <Editor editing={editing} onChange={setEditing} onDone={done} />
      ) : (
        <>
          <Header />
          {snippets && (
            <Library snippets={snippets} onNew={startNew} onEdit={edit} />
          )}
        </>
      )}
      <PageHelp label="Super Snippet Help">
        <Help />
      </PageHelp>
    </div>
  );
}
