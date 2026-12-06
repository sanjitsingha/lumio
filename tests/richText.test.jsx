import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it } from "vitest";
import { Formatted } from "../src/components/settings/RichText";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;
import { applyLink, characters, domAt, linkAddress, linkAt, parse, render, serialize, toggleFormat, trimSelection, writeCharacters } from "../src/utils/richText";

const shown = (md) => {
  const root = document.createElement("div");
  render(root, md);
  return root;
};

describe("the Text box's Markdown", () => {
  it("is shown as it looks, without its marks", () => {
    const root = shown("Hi **bold** *it* <u>under</u> ~~gone~~ [site](https://a.com)\nnext");
    expect(root.textContent).toBe("Hi bold it under gone sitenext");
    expect(root.querySelector("strong").textContent).toBe("bold");
    expect(root.querySelector("em").textContent).toBe("it");
    expect(root.querySelector("u").textContent).toBe("under");
    expect(root.querySelector("s").textContent).toBe("gone");
    const link = root.querySelector("a");
    expect([link.textContent, link.dataset.href, link.hasAttribute("href")]).toEqual(["site", "https://a.com", false]);
    expect(root.querySelectorAll("br")).toHaveLength(1);
  });

  it("comes back the same from what is shown", () => {
    for (const md of [
      "",
      "plain",
      "Hi **bold** and *it* and _old italic_ with <u>u</u> ~~s~~",
      "***both***",
      "[**bold link**](https://a.com) after",
      "line\n\nwith a gap\n",
      "{date format=\"d MMM\"} {cursor}",
      "snake_case_name 5 * 3 * 2 **not closed",
      "a ** b ** c",
    ]) {
      expect(serialize(shown(md)).text, md).toBe(md);
    }
  });

  it("leaves what is not a whole mark as text", () => {
    expect(parse("snake_case_name")).toEqual([{ text: "snake_case_name" }]);
    expect(parse("5 * 3 * 2")).toEqual([{ text: "5 * 3 * 2" }]);
    expect(parse("**open")).toEqual([{ text: "**open" }]);
    expect(parse("[no link](two words)")).toEqual([{ text: "[no link](two words)" }]);
    expect(parse("***both***")).toEqual([{ tag: "STRONG", mark: "**", children: [{ tag: "EM", mark: "*", children: [{ text: "both" }] }] }]);
  });

  it("maps places both ways", () => {
    const md = "Hi **bold** end\nx";
    const root = document.createElement("div");
    const points = render(root, md);
    const at = (k) => {
      const [node, offset] = domAt(root, points, k);
      return serialize(root, [{ node, offset }]).at[0];
    };
    // in the words, and just after the bold: outside it
    for (const k of [0, 3, 5, 9, 11, 14, 15, 16, 17]) expect(at(k), String(k)).toBe(k);
    // a place inside a mark goes to the words next to it
    expect(at(4)).toBe(5);
    expect(domAt(root, points, 11)[0].data).toBe(" end");
  });

  it("puts the caret on a last, empty line", () => {
    const root = document.createElement("div");
    const points = render(root, "a\n");
    const [node, offset] = domAt(root, points, 2);
    expect(node.childNodes[offset].dataset.tail).toBe("");
    expect(serialize(root, [{ node, offset }])).toEqual({ text: "a\n", at: [2] });
  });

  it("drops what the browser leaves behind", () => {
    const root = document.createElement("div");
    root.innerHTML = "<br>";
    expect(serialize(root).text).toBe("");
    root.innerHTML = "one<div>two</div><div>three&nbsp;four</div><strong></strong>";
    expect(serialize(root).text).toBe("one\ntwo\nthree four");
  });
});

describe("formatting by character", () => {
  const toggle = (md, words, id, which = 0) => {
    // the Markdown offsets of the shown words
    const chars = characters(md);
    const plain = chars.map((c) => c.ch).join("");
    let at = -1;
    for (let n = 0; n <= which; n++) at = plain.indexOf(words, at + 1);
    const start = chars[at].at;
    const end = chars[at + words.length - 1].at + 1;
    return toggleFormat(md, start, end, id);
  };

  it("turns formatting on and off without leaving marks behind", () => {
    expect(toggle("Hi there", "there", "bold").text).toBe("Hi **there**");
    expect(toggle("Hi **there**", "there", "bold").text).toBe("Hi there");
    // part of a bold phrase: only that part
    expect(toggle("**one two three**", "two", "bold").text).toBe("**one** two **three**");
    // the start of it
    expect(toggle("**one two**", "one", "bold").text).toBe("one **two**");
    // bold and italic together, and one of them taken away
    expect(toggle("Hi **there**", "there", "italic").text).toBe("Hi **_there_**");
    expect(toggle("Hi **_there_**", "there", "bold").text).toBe("Hi _there_");
    // a selection that is partly bold becomes all bold
    expect(toggle("**one** two", "one two", "bold").text).toBe("**one two**");
  });

  it("works on the word at the caret, and does nothing where there is none", () => {
    const md = "Hi **there** you";
    const caret = md.indexOf("ere");
    expect(toggleFormat(md, caret, caret, "bold")).toEqual({ text: "Hi there you", selection: [caret - 2, caret - 2] });
    expect(toggleFormat("Hi there", 3, 3, "underline").text).toBe("Hi <u>there</u>");
    expect(toggleFormat("a  b", 2, 2, "bold")).toBeNull();
    expect(toggleFormat("", 0, 0, "bold")).toBeNull();
  });

  it("writes italic inside a word with stars, and never across a line", () => {
    expect(toggle("foobar", "bar", "italic").text).toBe("foo*bar*");
    expect(toggle("one\ntwo", "one\ntwo", "bold").text).toBe("**one**\n**two**");
  });

  it("reads and writes the same Markdown", () => {
    for (const md of ["Hi **there** _you_", "[**bold link**](https://a.com) after", "<u>u</u> ~~s~~", "a\n\nb"]) {
      expect(writeCharacters(characters(md)).md, md).toBe(md);
    }
  });
});

describe("links", () => {
  it("are found at the selection or the caret", () => {
    const text = "see [the site](https://a.com) now";
    expect(linkAt(text, 5, 13)).toBe("https://a.com");
    expect(linkAt(text, 9, 9)).toBe("https://a.com");
    expect(linkAt(text, 0, 3)).toBeNull();
  });

  it("are made, changed and taken away", () => {
    expect(applyLink("see the site", 4, 12, "example.com")).toEqual({ text: "see [the site](https://example.com)", selection: [35, 35] });
    const text = "see [the site](https://a.com)";
    expect(applyLink(text, 9, 9, "https://b.org").text).toBe("see [the site](https://b.org)");
    expect(applyLink(text, 5, 13, "")).toEqual({ text: "see the site", selection: [4, 12] });
    expect(applyLink("see", 0, 3, "  ")).toBeNull();
    expect(applyLink("see", 1, 1, "a.com")).toBeNull();
  });

  it("keep addresses as typed, or make them web addresses", () => {
    expect(["mailto:a@b.c", "https://x.y", "{clipboard}", "lummo.space/docs"].map(linkAddress)).toEqual([
      "mailto:a@b.c",
      "https://x.y",
      "{clipboard}",
      "https://lummo.space/docs",
    ]);
  });

  it("never take in the spaces around the selection", () => {
    expect(trimSelection(" hi there  ", 0, 11)).toEqual([1, 9]);
    expect(trimSelection("   ", 0, 3)).toEqual([3, 3]);
  });
});

describe("the Preview", () => {
  it("shows the formatting, not its marks", () => {
    const host = document.createElement("div");
    const root = createRoot(host);
    act(() => root.render(<Formatted text={"Hi ***both*** <u>u</u> [site](https://a.com)\r\nnext"} />));
    expect(host.textContent).toBe("Hi both u site\nnext");
    expect(host.querySelector("strong em").textContent).toBe("both");
    expect(host.querySelector("u").textContent).toBe("u");
    expect([host.querySelector("a").textContent, host.querySelector("a").title, host.querySelector("a").hasAttribute("href")]).toEqual(["site", "https://a.com", false]);
    act(() => root.unmount());
  });
});
