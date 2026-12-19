// The little Markdown an answer uses, as data: it is drawn as elements, never as HTML.

const SYMBOLS = {
  times: "×", cdot: "·", div: "÷", pm: "±", mp: "∓", leq: "≤", le: "≤", geq: "≥", ge: "≥", neq: "≠", ne: "≠", approx: "≈",
  equiv: "≡", sim: "∼", propto: "∝", infty: "∞", to: "→", rightarrow: "→", leftarrow: "←", Rightarrow: "⇒", implies: "⇒",
  leftrightarrow: "↔", Leftrightarrow: "⇔", iff: "⇔", partial: "∂", nabla: "∇", sum: "∑", prod: "∏", int: "∫", oint: "∮",
  degree: "°", circ: "°", in: "∈", notin: "∉", subset: "⊂", subseteq: "⊆", cup: "∪", cap: "∩", forall: "∀", exists: "∃",
  emptyset: "∅", hbar: "ħ", ell: "ℓ", angle: "∠", perp: "⊥", parallel: "∥", ldots: "…", cdots: "⋯", dots: "…", star: "⋆",
  alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", varepsilon: "ε", zeta: "ζ", eta: "η", theta: "θ", iota: "ι",
  kappa: "κ", lambda: "λ", mu: "μ", nu: "ν", xi: "ξ", pi: "π", rho: "ρ", sigma: "σ", tau: "τ", upsilon: "υ", phi: "φ",
  varphi: "φ", chi: "χ", psi: "ψ", omega: "ω", Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Xi: "Ξ", Pi: "Π",
  Sigma: "Σ", Phi: "Φ", Psi: "Ψ", Omega: "Ω", log: "log", ln: "ln", sin: "sin", cos: "cos", tan: "tan", lim: "lim",
  max: "max", min: "min", exp: "exp",
};
const SUPERSCRIPT = Object.fromEntries(
  [..."0123456789+-−=()abcdefghijklmnoprstuvwxyz"].map((c, i) => [c, [..."⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ"][i]]),
);
const SUBSCRIPT = Object.fromEntries(
  [..."0123456789+-−=()aehijklmnoprstuvx"].map((c, i) => [c, [..."₀₁₂₃₄₅₆₇₈₉₊₋₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ"][i]]),
);

/** Marks kept by `script`, put back by `plainMath` once no mark is read any more. */
const KEPT = { "^": "\u0001", _: "\u0002" };

/** `^{10}` as ¹⁰, `_2` as ₂; what has no small letter keeps its mark (`^(q)`). */
function script(mark, text) {
  const table = mark === "^" ? SUPERSCRIPT : SUBSCRIPT;
  const small = [...text].map((c) => table[c]);
  if (text && small.every(Boolean)) return small.join("");
  return KEPT[mark] + ([...text].length > 1 ? `(${text})` : text);
}

/** What a formula written in LaTeX (`E = mc^2`, `\frac{a}{b}`) reads as in plain text: E = mc², a/b. */
export function plainMath(tex) {
  let text = tex
    .replace(/\\(?:text|mathrm|mathbf|mathit|textbf|textit|operatorname|mbox)\s*\{([^{}]*)\}/g, "$1")
    .replace(/\^\s*\{?\s*\\circ\s*\}?/g, "°")
    .replace(/\\left\s*\.?|\\right\s*\.?/g, "")
    .replace(/\\(?:,|;|:|!|quad|qquad)|~/g, " ")
    .replace(/\\\\/g, "; ")
    .replace(/\\([%$&#])/g, "$1")
    .replace(/\\([A-Za-z]+)/g, (whole, name) => (Object.hasOwn(SYMBOLS, name) ? SYMBOLS[name] : whole));
  // innermost first, so that a fraction of square roots comes out whole
  const group = (s) => (/^[\p{L}\p{N}.]+$/u.test(s) ? s : `(${s})`);
  for (let before = ""; before !== text; ) {
    before = text;
    text = text
      .replace(/\\[dt]?frac\s*\{([^{}]*)\}\s*\{([^{}]*)\}/g, (_, a, b) => `${group(a.trim())}/${group(b.trim())}`)
      .replace(/\\sqrt\s*\{([^{}]*)\}/g, (_, a) => `√${group(a.trim())}`)
      .replace(/([\^_])\s*\{([^{}]*)\}/g, (_, mark, a) => script(mark, a.trim()));
  }
  return text
    .replace(/\\sqrt/g, "√")
    .replace(/\\([A-Za-z]+)/g, "$1")
    .replace(/([\^_])\s*([^\s{}])/g, (_, mark, c) => script(mark, c))
    .replace(/\u0001/g, "^")
    .replace(/\u0002/g, "_")
    .replace(/[{}]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * `**bold**`, `*italic*` and `` `code` `` of one line, as `[{ text, bold?, italic?, code?, math? }]`; links become their text.
 * A star or underscore is italic only around words, so that `2 * 3 * 4` and `snake_case_name` stay as they are.
 * A formula (`$E = mc^2$`, `\(x\)`) is read as plain text (plainMath); a `$` must hug it, so that "$5 and $10" stays money.
 */
export function inline(line) {
  const parts = [];
  const pattern =
    /\*\*(.+?)\*\*|__(.+?)__|`([^`]+)`|\[([^\]]+)\]\([^)]*\)|(?<![*\w])\*(?![\s*])(.+?)(?<![\s*])\*(?![*\w])|(?<!\w)_(?![\s_])(.+?)(?<![\s_])_(?!\w)|\$\$(.+?)\$\$|\\\((.+?)\\\)|\\\[(.+?)\\\]|(?<![\\$\w])\$(?![\s$])((?:\\.|[^$\\])+?)(?<!\s)\$(?![\d$])/g;
  let from = 0;
  for (const match of line.matchAll(pattern)) {
    if (match.index > from) parts.push({ text: line.slice(from, match.index) });
    const bold = match[1] ?? match[2];
    const italic = match[5] ?? match[6];
    const math = match[7] ?? match[8] ?? match[9] ?? match[10];
    if (bold) parts.push({ text: bold.replace(/`/g, ""), bold: true });
    else if (match[3]) parts.push({ text: match[3], code: true });
    else if (italic) parts.push({ text: italic.replace(/`/g, ""), italic: true });
    else if (math) parts.push({ text: plainMath(math), math: true });
    else parts.push({ text: match[4] });
    from = match.index + match[0].length;
  }
  if (from < line.length) parts.push({ text: line.slice(from) });
  return parts;
}

/**
 * The blocks of a text that may still be being written:
 * `{ type: "text" | "heading", lines }`, `{ type: "list", items: [{ mark, text, depth }] }`,
 * `{ type: "code", text }` and `{ type: "math", text }`, a formula on lines of its own between `$$` or `\[ \]`, in plain text.
 */
export function blocks(text) {
  const out = [];
  let code = null;
  let math = null;
  for (const line of text.replace(/\r/g, "").split("\n")) {
    if (/^\s*```/.test(line) && !math) {
      if (code) code = null;
      else out.push((code = { type: "code", text: "" }));
      continue;
    }
    if (code) {
      code.text += (code.text ? "\n" : "") + line;
      continue;
    }
    if (/^\s*(\$\$|\\\[|\\\])\s*$/.test(line)) {
      if (math) math = null;
      else out.push((math = { type: "math", tex: "", ended: true }));
      continue;
    }
    if (math) {
      math.tex += ` ${line}`;
      continue;
    }
    const last = out.at(-1);
    if (!line.trim()) {
      if (last) last.ended = true;
      continue;
    }
    const heading = /^\s*#{1,6}\s+(.+?)\s*#*$/.exec(line);
    const item = /^(\s*)([-*•]|\d+[.)])\s+(.+)$/.exec(line);
    if (heading) out.push({ type: "heading", lines: [heading[1]], ended: true });
    else if (item) {
      const entry = { mark: /\d/.test(item[2]) ? item[2].replace(")", ".") : "•", text: item[3], depth: item[1].length >= 2 ? 1 : 0 };
      // a blank line between items does not end their list
      if (last?.type === "list") last.items.push(entry);
      else out.push({ type: "list", items: [entry] });
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      if (last) last.ended = true;
    } else if (last?.type === "text" && !last.ended) last.lines.push(line.trim());
    else out.push({ type: "text", lines: [line.trim()] });
  }
  return out.map(({ ended: _ended, tex, ...block }) => (block.type === "math" ? { ...block, text: plainMath(tex) } : block));
}
