import { describe, expect, it } from "vitest";
import { offersAi } from "../src/utils/quickAi";
import { blocks, inline, plainMath } from "../src/utils/markdown";
import { onlyAnswer } from "../src/hooks/useQuickAi";
import { withoutWeb } from "../src/utils/navigation";

const web = { kind: "web" };
const app = { kind: "app" };

describe("offersAi", () => {
  it("is offered where Enter searches the web", () => {
    expect(offersAi("photosynthesis", { top: web })).toBe(true);
    expect(offersAi("photosynthesis", { noResults: true })).toBe(true);
  });

  it("is not offered for an app, a file or an empty field", () => {
    expect(offersAi("chrome", { top: app })).toBe(false);
    expect(offersAi("visual studio code", { top: app })).toBe(false);
    expect(offersAi("  ", { top: web })).toBe(false);
  });

  it("is offered for a question even when something here matches", () => {
    for (const q of ["what is the meaning of photosynthesis", "who is the pm of india", "How does a bill pass", "bharat ka capital?", "translate good morning to hindi"])
      expect(offersAi(q, { top: { kind: "file" } }), q).toBe(true);
    expect(offersAi("what is", { top: app })).toBe(false);
    expect(offersAi("island of the sun", { top: { kind: "file" } })).toBe(false);
  });

  it("leaves Lummo's own answers alone", () => {
    expect(offersAi("what is 5 usd in inr", { top: web, answered: true })).toBe(false);
  });
});

describe("onlyAnswer", () => {
  it("leaves out thoughts and page marks, also while they are being written", () => {
    expect(onlyAnswer("<think>hm</think>\nYes")).toBe("Yes");
    expect(onlyAnswer("<think>hm")).toBe("");
    expect(onlyAnswer("It rose 【2†L6-L10】【2†L37】today")).toBe("It rose today");
    expect(onlyAnswer("It rose 【2†L")).toBe("It rose");
  });
});

describe("withoutWeb", () => {
  it("drops the web search and keeps the rest", () => {
    const file = { id: "f", kind: "file" };
    expect(withoutWeb([{ id: "web", results: [{ id: "w", kind: "web" }] }])).toEqual([]);
    expect(withoutWeb([{ id: "files", results: [file] }, { id: "web", results: [{ id: "w", kind: "web" }] }])).toEqual([{ id: "files", results: [file] }]);
  });
});

describe("markdown", () => {
  it("reads paragraphs, lists, headings and code", () => {
    expect(blocks("## Steps\n\nFirst line\nsame paragraph\n\nSecond\n\n1. one\n\n2) two\n   - inner\n```js\nlet a;\n\nb();\n```\n---\nEnd")).toEqual([
      { type: "heading", lines: ["Steps"] },
      { type: "text", lines: ["First line", "same paragraph"] },
      { type: "text", lines: ["Second"] },
      { type: "list", items: [{ mark: "1.", text: "one", depth: 0 }, { mark: "2.", text: "two", depth: 0 }, { mark: "•", text: "inner", depth: 1 }] },
      { type: "code", text: "let a;\n\nb();" },
      { type: "text", lines: ["End"] },
    ]);
  });

  it("copes with an answer still being written", () => {
    expect(blocks("")).toEqual([]);
    expect(blocks("Text **bo")).toEqual([{ type: "text", lines: ["Text **bo"] }]);
    expect(blocks("```\nhalf")).toEqual([{ type: "code", text: "half" }]);
  });

  it("never makes HTML or links", () => {
    expect(inline("a **b** `c` [d](https://x.y) <img src=x>")).toEqual([
      { text: "a " }, { text: "b", bold: true }, { text: " " }, { text: "c", code: true }, { text: " " }, { text: "d" }, { text: " <img src=x>" },
    ]);
    expect(inline("2 * 3 * 4")).toEqual([{ text: "2 * 3 * 4" }]);
  });

  it("reads a formula as plain text and leaves money alone", () => {
    expect(inline("His formula, $E = mc^2$, is famous.")).toEqual([{ text: "His formula, " }, { text: "E = mc²", math: true }, { text: ", is famous." }]);
    expect(inline("\\(H_2O\\) and $$a^{10}$$")).toEqual([{ text: "H₂O", math: true }, { text: " and " }, { text: "a¹⁰", math: true }]);
    for (const money of ["It costs $5 and $10.", "between $5-$10", "Prices: $20/$30", "$100", "a $ sign"]) expect(inline(money), money).toEqual([{ text: money }]);
    expect(blocks("Energy:\n$$\nE = \\frac{1}{2} m v^2\n$$\nDone")).toEqual([
      { type: "text", lines: ["Energy:"] },
      { type: "math", text: "E = 1/2 m v²" },
      { type: "text", lines: ["Done"] },
    ]);
  });

  it("writes LaTeX the way it reads", () => {
    const cases = {
      "E = mc^2": "E = mc²",
      "\\frac{a+b}{2}": "(a+b)/2",
      "\\sqrt{\\frac{1}{x}}": "√(1/x)",
      "x \\times 10^{-3} \\approx \\pi": "x × 10⁻³ ≈ π",
      "v_{max} = 30\\,\\text{m/s}": "vₘₐₓ = 30 m/s",
      "e^{i\\pi} + 1 = 0": "e^(iπ) + 1 = 0",
      "25^\\circ C": "25°C",
      "\\Delta G \\leq 0": "Δ G ≤ 0",
      "\\left( \\alpha \\right)": "( α )",
      "50\\%": "50%",
    };
    for (const [tex, plain] of Object.entries(cases)) expect(plainMath(tex), tex).toBe(plain);
  });

  it("reads italics around words only", () => {
    expect(inline("*Note: figures change.*")).toEqual([{ text: "Note: figures change.", italic: true }]);
    expect(inline("a _very_ big **b** and *c*.")).toEqual([
      { text: "a " }, { text: "very", italic: true }, { text: " big " }, { text: "b", bold: true }, { text: " and " }, { text: "c", italic: true }, { text: "." },
    ]);
    for (const plain of ["2*3*4", "2 * 3 * 4", "my_var_name", "a * b*", "*half written", "x = 5*"]) expect(inline(plain), plain).toEqual([{ text: plain }]);
  });
});
