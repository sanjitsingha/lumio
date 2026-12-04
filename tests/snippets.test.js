import { describe, expect, it } from "vitest";
import {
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
    expect(form).toEqual({ name: "Thanks reply", keyword: "", tags: "work, replies", text: LIBRARY[2].text });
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

describe("Super Snippet import", () => {
  it("says what an import did", () => {
    expect(importLines({ imported: 3, skipped: 1, invalid: 2, keywordDropped: ["Second address"] })).toEqual([
      "Imported 3 snippets.",
      "1 snippet was here already.",
      "2 snippets could not be read: they have no name or text, or too much text.",
      "Imported without a keyword, as another snippet has it or it cannot be one: Second address.",
    ]);
    expect(importLines({ imported: 0, skipped: 4, invalid: 0, keywordDropped: [] })).toEqual(["Nothing new: every snippet in the file is here already."]);
    expect(importLines({ imported: 0, skipped: 0, invalid: 0, keywordDropped: [] })).toEqual(["There were no snippets in the file to import."]);
  });
});
