/** What a copy of a text box needs from it to lay its text out the same way. */
const COPIED = [
  "boxSizing",
  "paddingTop",
  "paddingRight",
  "paddingBottom",
  "paddingLeft",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "fontVariant",
  "letterSpacing",
  "lineHeight",
  "textTransform",
  "textIndent",
  "wordSpacing",
  "tabSize",
  "wordBreak",
];

/**
 * Where the caret at `index` is drawn in the text box `area`, in pixels from
 * its top left as it is scrolled now: `{ top, left, height }`. Found by
 * laying the text out again in a hidden copy of the box and measuring there.
 */
export function caretPoint(area, index) {
  const style = getComputedStyle(area);
  const copy = document.createElement("div");
  for (const name of COPIED) copy.style[name] = style[name];
  Object.assign(copy.style, {
    position: "absolute",
    top: "0",
    left: "-9999px",
    visibility: "hidden",
    overflow: "hidden",
    border: "0",
    // the width the text wraps in: the box's, less its scroll bar
    boxSizing: "border-box",
    width: `${area.clientWidth}px`,
    whiteSpace: "pre-wrap",
    overflowWrap: "break-word",
  });
  copy.textContent = area.value.slice(0, index);
  const mark = document.createElement("span");
  mark.textContent = area.value.slice(index) || ".";
  copy.appendChild(mark);
  document.body.appendChild(copy);
  const point = {
    top: area.clientTop + mark.offsetTop - area.scrollTop,
    left: area.clientLeft + mark.offsetLeft - area.scrollLeft,
    height: parseFloat(style.lineHeight) || mark.offsetHeight,
  };
  copy.remove();
  return point;
}
