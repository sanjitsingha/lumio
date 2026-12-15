import { describe, expect, it } from "vitest";
import {
  allTags,
  characterCount,
  draftOf,
  firstLine,
  formOf,
  FORMATS,
  PLACEHOLDERS,
  applyFormat,
  matchPlaceholders,
  placeholderTyped,
  insertPlaceholder,
  isChanged,
  problemsOf,
  searchSnippets,
  snippetCount,
  splitAtCursor,
  startingValues,
} from "../src/utils/snippets";

const snippet = (name, more = {}) => ({ id: name, name, text: "", keyword: null, tags: [], pinned: false, useCount: 0, lastUsedAt: null, ...more });

const LIBRARY = [
  snippet("Hospital address", { keyword: ";addr", text: "KINS Hospital, Sevoke More", tags: ["Work"] }),
  snippet("Today", { keyword: ";td", text: '{date format="dd-MM-yyyy"}', tags: ["dates"] }),
  snippet("Thanks reply", { text: "Thank you for writing to us.\nWe will be in touch.", tags: ["work", "replies"] }),
  snippet("Café menu", { text: "Coffee, tea" }),
];
const names = (found) => found.map((s) => s.name);

describe("Super Snippet search", () => {
  it("finds by keyword, name, tag and text, best first", () => {
    expect(names(searchSnippets(LIBRARY, ";addr"))).toEqual(["Hospital address"]);
    expect(names(searchSnippets(LIBRARY, "add"))).toEqual(["Hospital address"]);
    expect(names(searchSnippets(LIBRARY, "to"))).toEqual(["Today", "Thanks reply"]);
    expect(names(searchSnippets(LIBRARY, "replies"))).toEqual(["Thanks reply"]);
    expect(names(searchSnippets(LIBRARY, "sevoke"))).toEqual(["Hospital address"]);
    // every word must match
    expect(names(searchSnippets(LIBRARY, "thanks touch"))).toEqual(["Thanks reply"]);
    expect(searchSnippets(LIBRARY, "thanks nowhere")).toEqual([]);
    // accents and case do not matter; letters in order are a last resort
    expect(names(searchSnippets(LIBRARY, "CAFE"))).toEqual(["Café menu"]);
    expect(names(searchSnippets(LIBRARY, "hadr"))).toEqual(["Hospital address"]);
  });

  it("puts pinned snippets first, then the more used", () => {
    const library = [snippet("Alpha"), snippet("Beta", { useCount: 3 }), snippet("Gamma", { pinned: true }), snippet("Delta", { useCount: 3, lastUsedAt: 50 })];
    expect(names(searchSnippets(library, ""))).toEqual(["Gamma", "Delta", "Beta", "Alpha"]);
    // a better match beats more use
    expect(names(searchSnippets([snippet("Banana", { useCount: 9 }), snippet("Ban")], "ban"))).toEqual(["Ban", "Banana"]);
  });

  it("filters by tag", () => {
    expect(names(searchSnippets(LIBRARY, "", "work"))).toEqual(["Hospital address", "Thanks reply"]);
    expect(names(searchSnippets(LIBRARY, "thanks", "dates"))).toEqual([]);
    expect(allTags(LIBRARY)).toEqual(["dates", "replies", "Work"]);
  });
});

describe("Super Snippet rows and the editor", () => {
  it("shows a row's first line", () => {
    expect(firstLine("\n\n  Thank you for writing.\nMore")).toBe("Thank you for writing.");
    expect(firstLine("x".repeat(200), 10)).toBe(`${"x".repeat(9)}…`);
    expect(firstLine("")).toBe("");
  });

  it("counts characters as the backend does", () => {
    expect(characterCount("নমস্কার 🙏")).toBe(9);
    expect([1, 12, 1500].map(snippetCount)).toEqual(["1 snippet", "12 snippets", "1,500 snippets"]);
  });

  it("turns a snippet into a form and the form into a draft", () => {
    const form = formOf(LIBRARY[2]);
    expect(form).toEqual({ name: "Thanks reply", prefix: "/", keyword: "", tags: "work, replies", text: LIBRARY[2].text });
    expect(draftOf({ ...form, keyword: "  ", tags: " a, , b ,a" }, "id1")).toEqual({
      id: "id1",
      name: "Thanks reply",
      text: LIBRARY[2].text,
      keyword: null,
      tags: ["a", "b", "a"],
    });
    expect(isChanged(form, LIBRARY[2])).toBe(false);
    expect(isChanged({ ...form, tags: "work,replies" }, LIBRARY[2])).toBe(false);
    expect(isChanged({ ...form, name: "Other" }, LIBRARY[2])).toBe(true);
    expect(isChanged(formOf(null), null)).toBe(false);
  });

  it("keeps the keyword's / before the box and puts it back on saving", () => {
    const saved = snippet("Address", { keyword: "/addr" });
    expect(formOf(saved).keyword).toBe("addr");
    expect(draftOf(formOf(saved)).keyword).toBe("/addr");
    expect(isChanged(formOf(saved), saved)).toBe(false);
    // what is typed after it, trimmed; an empty box is no keyword, not a lone "/"
    expect(draftOf({ ...formOf(null), keyword: " sig " }).keyword).toBe("/sig");
    expect(draftOf({ ...formOf(null), keyword: "  " }).keyword).toBeNull();
  });

  it("lets a keyword start with ; or ~ in place of /", () => {
    for (const keyword of [";addr", "~addr"]) {
      const saved = snippet("Address", { keyword });
      expect(formOf(saved)).toMatchObject({ prefix: keyword[0], keyword: "addr" });
      expect(draftOf(formOf(saved)).keyword).toBe(keyword);
      expect(isChanged(formOf(saved), saved)).toBe(false);
    }
    // a new snippet starts with "/"; picking another changes the keyword saved
    expect(formOf(null).prefix).toBe("/");
    expect(draftOf({ ...formOf(null), prefix: ";", keyword: "sig" }).keyword).toBe(";sig");
    const saved = snippet("Address", { keyword: "/addr" });
    expect(isChanged({ ...formOf(saved), prefix: "~" }, saved)).toBe(true);
    // with no keyword, the start alone is nothing to save
    expect(isChanged({ ...formOf(null), prefix: ";" }, null)).toBe(false);
    // a keyword saved with none of them keeps all its characters, after "/"
    expect(formOf(snippet("Old", { keyword: "addr" }))).toMatchObject({ prefix: "/", keyword: "addr" });
  });

  it("sorts what the check found by field", () => {
    const check = { errors: [{ field: "keyword", message: "Taken" }], warnings: [{ field: "text", message: "Unknown" }] };
    expect(problemsOf(check, "keyword")).toEqual({ errors: ["Taken"], warnings: [] });
    expect(problemsOf(check, "text")).toEqual({ errors: [], warnings: ["Unknown"] });
    expect(problemsOf(null, "name")).toEqual({ errors: [], warnings: [] });
  });
});

describe("Super Snippet placeholders", () => {
  it("puts a placeholder in at the cursor, its value ready to type over", () => {
    expect(insertPlaceholder("Hi ", 3, 3, "{date}")).toEqual({ text: "Hi {date}", selection: [9, 9] });
    expect(insertPlaceholder("Dear X,", 5, 6, '{argument name="name"}')).toEqual({ text: 'Dear {argument name="name"},', selection: [21, 25] });
  });

  it("follows what is typed after a { to suggest placeholders", () => {
    // the word after the "{", up to the caret
    expect(placeholderTyped("Hi {da", 3, 6)).toBe("da");
    expect(placeholderTyped("Hi {", 3, 4)).toBe("");
    expect(placeholderTyped("Hi {date and", 3, 12)).toBe("date and");
    // left: the caret went back over the "{", or a "}", a line or a sign was typed
    expect(placeholderTyped("Hi {da", 3, 3)).toBeNull();
    expect(placeholderTyped("Hi {date}", 3, 9)).toBeNull();
    expect(placeholderTyped("Hi {da\nx", 3, 8)).toBeNull();
    expect(placeholderTyped("Hi {1", 3, 5)).toBeNull();
    expect(placeholderTyped("Hi da", 3, 5)).toBeNull();

    const labels = (typed) => matchPlaceholders(typed).map((p) => p.label);
    expect(labels("")).toHaveLength(PLACEHOLDERS.length);
    expect(labels("da")).toEqual(["Date", "Date and Time", "Day"]);
    expect(labels("DATE")).toEqual(["Date", "Date and Time"]);
    // by its name as written in the text, and by a word inside it
    expect(labels("datet")).toEqual(["Date and Time"]);
    expect(labels("time")).toEqual(["Time", "Date and Time"]);
    expect(labels("clip")).toEqual(["Clipboard"]);
    expect(labels("zzz")).toEqual([]);
  });

  it("puts formatting marks around the selection and takes them out again", () => {
    const [bold, italic, underline, , link] = FORMATS;
    // around the selected word, which stays selected
    expect(applyFormat("Hi there", 3, 8, bold)).toEqual({ text: "Hi **there**", selection: [5, 10] });
    expect(applyFormat("Hi there", 3, 8, underline)).toEqual({ text: "Hi <u>there</u>", selection: [6, 11] });
    // pressed again, the marks come off, whether they are outside the selection or in it
    expect(applyFormat("Hi **there**", 5, 10, bold)).toEqual({ text: "Hi there", selection: [3, 8] });
    expect(applyFormat("Hi **there**", 3, 12, bold)).toEqual({ text: "Hi there", selection: [3, 8] });
    // another format's marks are left alone
    expect(applyFormat("Hi **there**", 5, 10, italic)).toEqual({ text: "Hi ***there***", selection: [6, 11] });
    // nothing selected: the marks, with the caret between them
    expect(applyFormat("Hi ", 3, 3, bold)).toEqual({ text: "Hi ****", selection: [5, 5] });
    // a link selects its address to be pasted over; without words, the caret goes where they go
    expect(applyFormat("See docs", 4, 8, link)).toEqual({ text: "See [docs](url)", selection: [11, 14] });
    expect(applyFormat("See ", 4, 4, link)).toEqual({ text: "See [](url)", selection: [5, 5] });
  });

  it("finds where {cursor} puts the caret", () => {
    expect(splitAtCursor("Hello world", 5)).toEqual(["Hello ", "world"]);
    expect(splitAtCursor("Hello", null)).toEqual(["Hello", ""]);
    expect(splitAtCursor("a🙏b", 2)).toEqual(["a", "🙏b"]);
    expect(splitAtCursor("one\r\ntwo", 4)).toEqual(["one", "\r\ntwo"]);
    expect(splitAtCursor("ab", 0)).toEqual(["ab", ""]);
  });

  it("starts arguments at their defaults", () => {
    const fields = [
      { key: "patient", label: "patient", default: null, options: [] },
      { key: "dept", label: "dept", default: null, options: ["Urology", "Medicine"] },
      { key: "#1", label: "Argument 1", default: "Sir", options: [] },
    ];
    expect(startingValues(fields)).toEqual({ patient: "", dept: "Urology", "#1": "Sir" });
    expect(startingValues(fields, { patient: "Rina" })).toEqual({ patient: "Rina", dept: "Urology", "#1": "Sir" });
  });
});
