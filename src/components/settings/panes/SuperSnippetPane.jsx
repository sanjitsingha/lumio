import { useEffect, useId, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  Braces,
  ChevronDown,
  CircleCheck,
  CircleHelp,
  Copy,
  CopyPlus,
  FileDown,
  FileUp,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { Button, Select } from "../../common/controls";
import { MenuButton } from "../../common/Menu";
import { PANES, PaneIcon } from "../Sidebar";
import { PageMenu } from "../PageMenu";
import { useSnippets } from "../../../hooks/useSnippets";
import { api, errorMessage } from "../../../services/tauri";
import { toast } from "../../../stores/toastStore";
import {
  MAX_TEXT,
  PLACEHOLDERS,
  allTags,
  characterCount,
  draftOf,
  firstLine,
  formOf,
  importLines,
  insertPlaceholder,
  isChanged,
  problemsOf,
  searchSnippets,
  snippetCount,
  splitAtCursor,
  startingValues,
} from "../../../utils/snippets";
import { cx } from "../../../utils/cx";

const pane = PANES.find((p) => p.id === "supersnippet");
/** The search field: a line under it, as Download Any's link field has. */
const FIELD =
  "h-[34px] rounded-none border-b border-separator-strong bg-transparent text-[13px] text-label outline-none placeholder:text-tertiary focus:border-accent";
/** The editor's boxes. */
const INPUT =
  "w-full rounded-[5px] bg-surface px-2.5 py-[6px] text-[13px] text-label shadow-control outline-none placeholder:text-tertiary dark:bg-raised";
/** The tag filter's button: no background, gray under the pointer. */
const SELECT = "h-[30px] justify-between rounded-[7px] px-2.5 enabled:hover:bg-fill-strong";
/** What the page was doing, kept while other pages are shown. */
let kept = { query: "", tag: null, selectedId: null, editing: null };

/** Ctrl with a letter (and Shift when `shift`), nothing else. */
const chord = (e, letter, shift = false) =>
  (e.ctrlKey || e.metaKey) && !e.altKey && e.shiftKey === shift && e.key.toLowerCase() === letter;

function Header() {
  return (
    <div className="flex flex-col items-center pt-8 pb-8 text-center">
      <PaneIcon icon={pane.icon} size={96} />
      <h1 className="mt-3 text-[22px] font-semibold tracking-[-0.01em] text-label">{pane.label}</h1>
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
  if (preview?.error) body = <span className="font-sans text-tertiary">No preview while the text has a mistake.</span>;
  else if (rendered && rendered.text === "") body = <span className="font-sans text-tertiary">Nothing yet.</span>;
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
      className="selectable max-h-[220px] min-h-[36px] overflow-y-auto rounded-[5px] border-[0.5px] border-separator bg-bg px-3 py-2 font-mono text-[12px] leading-[18px] break-words whitespace-pre-wrap text-label"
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
              className={cx(INPUT, "h-[28px] py-0 text-[12.5px]")}
            />
          )}
        </label>
      ))}
    </div>
  );
}

/** What an import did, until it is put away. */
function Notice({ lines, onDismiss }) {
  return (
    <div role="status" className="mb-4 flex gap-2.5 rounded-[6px] bg-surface px-3.5 py-2.5">
      <CircleCheck size={15} aria-hidden className="mt-px shrink-0 text-success" />
      <div className="flex-1 space-y-0.5 text-[12px] leading-[17px] text-label">
        {lines.map((line) => (
          <p key={line}>{line}</p>
        ))}
      </div>
      <button type="button" aria-label="Dismiss" onClick={onDismiss} className="self-start text-secondary hover:text-label">
        <X size={14} />
      </button>
    </div>
  );
}

function Empty({ onNew, onImport }) {
  return (
    <div className="flex flex-col items-center rounded-[6px] bg-surface px-6 py-8 text-center">
      <div className="text-[13px] font-medium text-label">No snippets yet</div>
      <p className="mt-1 max-w-[400px] text-[12px] leading-[17px] text-secondary">
        Keep the text you write again and again, like an address, a reply or today&apos;s date, and put it in with a few keys.
      </p>
      <div className="mt-4 flex gap-1">
        <PageButton icon={Plus} tone="accent" onClick={onNew}>
          New Snippet
        </PageButton>
        <PageButton icon={FileDown} onClick={onImport}>
          Import Snippets
        </PageButton>
      </div>
    </div>
  );
}

/**
 * The snippets, searched and filtered by tag. The one selected shows what it
 * puts in, asks for its values, and has its commands; Enter copies it.
 */
function Library({ snippets, notice, onDismissNotice, onNew, onEdit, onImport }) {
  const [query, setQuery] = useState(kept.query);
  const [tag, setTag] = useState(kept.tag);
  const [selectedId, setSelectedId] = useState(kept.selectedId);
  const [deleting, setDeleting] = useState(null);
  // values typed for each snippet's arguments, by snippet
  const [typed, setTyped] = useState({});
  const [preview, setPreview] = useState(null);
  const search = useRef(null);
  const rows = useRef(new Map());
  const scrollToSelected = useRef(true);

  const tags = useMemo(() => allTags(snippets), [snippets]);
  // a tag no snippet has any more filters nothing
  const activeTag = tag && tags.some((t) => t.toLowerCase() === tag.toLowerCase()) ? tag : null;
  const results = useMemo(() => searchSnippets(snippets, query, activeTag), [snippets, query, activeTag]);
  const selected = results.find((s) => s.id === selectedId) ?? results[0] ?? null;
  const typedHere = selected ? typed[selected.id] : undefined;

  useEffect(() => {
    kept = { ...kept, query, tag: activeTag, selectedId: selected?.id ?? null };
  });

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
  const onQuery = (next) => {
    setQuery(next);
    select(null);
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
    const inSearch = e.target === search.current;
    const inField = !inSearch && (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA");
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
    } else if (inSearch && e.key === "Enter" && !e.ctrlKey && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      copy(selected);
    } else if (!inField && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      move(e.key === "ArrowDown" ? 1 : -1);
    } else if (inSearch && e.key === "Escape" && query) {
      e.preventDefault();
      onQuery("");
    }
  };

  return (
    <div onKeyDown={onKeyDown}>
      {notice && <Notice lines={notice} onDismiss={onDismissNotice} />}
      <div className="mb-4 flex items-center gap-2">
        <div className="relative min-w-0 flex-1">
          <Search size={14} aria-hidden className="pointer-events-none absolute top-1/2 left-1 -translate-y-1/2 text-tertiary" />
          <input
            ref={search}
            autoFocus
            value={query}
            onChange={(e) => onQuery(e.target.value)}
            placeholder="Search snippets"
            aria-label="Search snippets"
            spellCheck={false}
            autoComplete="off"
            className={cx(FIELD, "w-full pr-1 pl-6")}
          />
        </div>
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
        <PageButton icon={Plus} onClick={onNew} title="New Snippet (Ctrl+N)">
          New Snippet
        </PageButton>
      </div>

      {snippets.length === 0 ? (
        <Empty onNew={onNew} onImport={onImport} />
      ) : results.length === 0 ? (
        <p className="px-1 py-6 text-center text-[12.5px] text-secondary">
          {query.trim() ? `No snippets match “${query.trim()}”.` : "No snippets have this tag."}
        </p>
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
      )}
      {snippets.length > 0 && <p className="mt-2 px-1 text-[11.5px] text-tertiary">{snippetCount(snippets.length)}</p>}
    </div>
  );
}

function Problems({ errors = [], warnings = [], hint }) {
  if (errors.length === 0 && warnings.length === 0 && !hint) return null;
  return (
    <div className="mt-1.5 space-y-1 text-[11.5px] leading-[15px]">
      {errors.map((m) => (
        <p key={m} className="text-danger">
          {m}
        </p>
      ))}
      {warnings.map((m) => (
        <p key={m} className="text-warning">
          {m}
        </p>
      ))}
      {errors.length === 0 && warnings.length === 0 && <p className="text-tertiary">{hint}</p>}
    </div>
  );
}

/** Writing a snippet: a new one (`original` none) or a change to one. */
function Editor({ editing, onChange, onDone }) {
  const { original, form } = editing;
  const id = original?.id ?? null;
  const ids = { name: useId(), keyword: useId(), tags: useId(), text: useId() };
  const fieldRefs = { name: useRef(null), keyword: useRef(null), text: useRef(null) };
  const [check, setCheck] = useState(null);
  const [preview, setPreview] = useState(null);
  const [touched, setTouched] = useState({});
  const [tried, setTried] = useState(false);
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
  const touch = (key) => setTouched((t) => ({ ...t, [key]: true }));
  // that a name or text is missing is said once it has been left empty, not before
  const problems = (field) => {
    const found = problemsOf(check, field);
    const shown = field === "keyword" || tried || touched[field] || form[field].trim() !== "";
    return shown ? found : { errors: [], warnings: found.warnings };
  };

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
          setTried(true);
          fieldRefs[wrong.field]?.current?.focus();
          return null;
        }
        return api.saveSnippet(draft).then((saved) => onDone(saved));
      })
      .catch((e) => toast.error(errorMessage(e)))
      .finally(() => setSaving(false));
  };
  const leave = () => (isChanged(form, original) ? setLeaving(true) : onDone(null));

  const insert = (placeholder) => {
    const area = fieldRefs.text.current;
    const { text, selection } = insertPlaceholder(form.text, area.selectionStart, area.selectionEnd, placeholder);
    set("text", text);
    requestAnimationFrame(() => {
      area.focus();
      area.setSelectionRange(...selection);
    });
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

      <div className="mb-4 grid grid-cols-[minmax(0,1fr)_200px] gap-4">
        <div className="min-w-0">
          <label htmlFor={ids.name} className="mb-1.5 block text-[12px] text-secondary">
            Name
          </label>
          <input
            id={ids.name}
            ref={fieldRefs.name}
            autoFocus
            value={form.name}
            onChange={(e) => set("name", e.target.value)}
            onBlur={() => touch("name")}
            placeholder="Hospital address"
            spellCheck={false}
            autoComplete="off"
            className={INPUT}
          />
          <Problems {...problems("name")} />
        </div>
        <div className="min-w-0">
          <label htmlFor={ids.keyword} className="mb-1.5 block text-[12px] text-secondary">
            Keyword
          </label>
          <input
            id={ids.keyword}
            ref={fieldRefs.keyword}
            value={form.keyword}
            onChange={(e) => set("keyword", e.target.value)}
            placeholder=";addr"
            spellCheck={false}
            autoComplete="off"
            className={cx(INPUT, "font-mono text-[12.5px]")}
          />
          <Problems {...problems("keyword")} hint="Optional. Typed anywhere, it is replaced by the snippet; start it with ; or // so it is not typed by accident." />
        </div>
      </div>

      <div className="mb-4">
        <label htmlFor={ids.tags} className="mb-1.5 block text-[12px] text-secondary">
          Tags
        </label>
        <input
          id={ids.tags}
          value={form.tags}
          onChange={(e) => set("tags", e.target.value)}
          placeholder="work, replies"
          spellCheck={false}
          autoComplete="off"
          className={INPUT}
        />
        <Problems hint="Optional; separate them with commas." />
      </div>

      <div className="mb-4">
        <div className="mb-1.5 flex items-center gap-2">
          <label htmlFor={ids.text} className="text-[12px] text-secondary">
            Text
          </label>
          <MenuButton
            label="Insert Placeholder"
            entries={PLACEHOLDERS.map((p) => ({ label: p.label, detail: p.insert, code: true, onSelect: () => insert(p.insert) }))}
            className={(open) =>
              cx("flex h-[22px] items-center gap-1 rounded-[5px] px-1.5 text-[12px] text-accent hover:bg-fill-strong", open && "bg-fill-strong")
            }
          >
            <Braces size={12} aria-hidden />
            Insert Placeholder
            <ChevronDown size={12} aria-hidden />
          </MenuButton>
          <span className={cx("ml-auto text-[11px] tabular-nums", count > MAX_TEXT ? "text-danger" : "text-tertiary")}>
            {count.toLocaleString("en-US")} / {MAX_TEXT.toLocaleString("en-US")}
          </span>
        </div>
        <textarea
          id={ids.text}
          ref={fieldRefs.text}
          value={form.text}
          onChange={(e) => set("text", e.target.value)}
          onBlur={() => touch("text")}
          rows={9}
          spellCheck={false}
          placeholder="KINS Hospital, Sevoke More, Hill Cart Rd, Siliguri"
          className={cx(INPUT, "block min-h-[150px] resize-y font-mono text-[12.5px] leading-[19px]")}
        />
        <Problems {...problems("text")} />
      </div>

      <div className="mb-1.5 text-[12px] text-secondary">Preview</div>
      <PreviewBox preview={preview} />
    </div>
  );
}

/** Super Snippet: text kept to be put in quickly, filled in with dates, the clipboard and values asked for. */
export default function SuperSnippetPane() {
  const snippets = useSnippets();
  const [editing, setEditingNow] = useState(kept.editing);
  const [notice, setNotice] = useState(null);

  const setEditing = (next) => {
    kept = { ...kept, editing: next };
    setEditingNow(next);
  };
  const startNew = () => setEditing({ original: null, form: formOf(null) });
  const edit = (snippet) => setEditing({ original: snippet, form: formOf(snippet) });
  // back to the list, with a snippet just saved shown and selected
  const done = (saved) => {
    if (saved) kept = { ...kept, query: "", tag: null, selectedId: saved.id };
    setEditing(null);
  };

  const importFile = () =>
    api
      .importSnippets()
      .then((summary) => summary && setNotice(importLines(summary)))
      .catch((e) => toast.error(errorMessage(e)));
  const exportFile = () =>
    api
      .exportSnippets()
      .then((made) => made && toast.success(`Exported ${snippetCount(made.count)} to ${made.fileName}`))
      .catch((e) => toast.error(errorMessage(e)));

  return (
    <div>
      {editing ? (
        <Editor editing={editing} onChange={setEditing} onDone={done} />
      ) : (
        <>
          <Header />
          {snippets && (
            <Library snippets={snippets} notice={notice} onDismissNotice={() => setNotice(null)} onNew={startNew} onEdit={edit} onImport={importFile} />
          )}
        </>
      )}
      <PageMenu
        label="Super Snippet"
        entries={[
          { icon: FileDown, label: "Import Snippets…", onSelect: importFile },
          { icon: FileUp, label: "Export Snippets…", onSelect: exportFile },
          // not linked to anything yet
          { icon: CircleHelp, label: "Docs", onSelect: () => {} },
        ]}
      />
    </div>
  );
}
