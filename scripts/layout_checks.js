// Real DOM geometry checks. Returns structured violations; no layout is modified.
const rect = (e) => {
  const r = e.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
};
const selector = (e) => {
  if (e.id) return "#" + e.id;
  return (
    e.tagName.toLowerCase() +
    (e.classList.length ? "." + [...e.classList].join(".") : "") +
    ":nth-child(" +
    ([...e.parentElement.children].indexOf(e) + 1) +
    ")"
  );
};
const shown = (e) => {
  for (let p = e.parentElement; p; p = p.parentElement) {
    if (
      p.matches("details:not([open])") &&
      !p.querySelector(":scope > summary")?.contains(e)
    )
      return false;
  }
  const r = e.getBoundingClientRect(),
    s = getComputedStyle(e);
  return (
    r.width > 0 &&
    r.height > 0 &&
    s.visibility !== "hidden" &&
    s.display !== "none" &&
    !e.closest("[hidden],[inert]")
  );
};
const overlap = (a, b) =>
  Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > 1 &&
  Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > 1;
const issues = [];
const add = (kind, e, other, extra = {}) =>
  issues.push({
    kind,
    selector: selector(e),
    rect: rect(e),
    ...(other ? { other: selector(other), otherRect: rect(other) } : {}),
    ...extra,
  });
const cards = [
  ...document.querySelectorAll(
    "main > *, .settings-page > *, .settings-content > *, .preset-grid > *, .home-flow-grid > *, .home-frequency-grid > *, .conversion-layout > *, .settings-card, .file-panel, .settings-panel, .preferences, .home-section, .drop-zone",
  ),
]
  .filter(shown)
  .filter(
    (e) =>
      getComputedStyle(e).position !== "absolute" &&
      getComputedStyle(e).position !== "fixed",
  );
for (let i = 0; i < cards.length; i++)
  for (let j = i + 1; j < cards.length; j++) {
    const a = cards[i],
      b = cards[j];
    if (a.parentElement !== b.parentElement) continue;
    const ar = rect(a),
      br = rect(b);
    if (overlap(ar, br)) add("sibling-intersection", a, b);
    const horizontal =
      Math.min(ar.x + ar.w, br.x + br.w) - Math.max(ar.x, br.x) > 1;
    const vertical =
      Math.min(ar.y + ar.h, br.y + br.h) - Math.max(ar.y, br.y) > 1;
    const gap = horizontal
      ? Math.max(br.y - ar.y - ar.h, ar.y - br.y - br.h)
      : vertical
        ? Math.max(br.x - ar.x - ar.w, ar.x - br.x - br.w)
        : null;
    if (gap !== null && gap >= -0.5 && gap < 7.5)
      add("card-gap-under-8", a, b, { gap });
  }
if (document.documentElement.scrollWidth > innerWidth + 1)
  issues.push({
    kind: "horizontal-page-scroll",
    width: innerWidth,
    scrollWidth: document.documentElement.scrollWidth,
  });
for (const e of document.querySelectorAll('.main main,.quick-panel')) {
  if(shown(e) && e.scrollWidth > e.clientWidth + 1) add('horizontal-page-scroll',e,null,{clientWidth:e.clientWidth,scrollWidth:e.scrollWidth});
}
for (const e of cards) {
  if(e.scrollWidth > e.clientWidth + 2) add('card-content-overflow',e,null,{clientWidth:e.clientWidth,scrollWidth:e.scrollWidth});
}
for (const e of document.querySelectorAll(
  "p,h1,h2,h3,small,strong,label,button,span,dd,code,pre,[role=combobox]",
)) {
  if (!shown(e)) continue;
  const s = getComputedStyle(e);
  // An explicit ellipsis with a full-path tooltip is intentional truncation, not lost text.
  if (
    e.scrollWidth > e.clientWidth + 2 &&
    e.clientWidth > 0 &&
    !(s.textOverflow === "ellipsis" && e.getAttribute("title"))
  )
    add("text-overflow", e, null, {
      clientWidth: e.clientWidth,
      scrollWidth: e.scrollWidth,
    });
}
for (const e of document.querySelectorAll(
  "button,input,select,textarea,[role=combobox]",
)) {
  if (!shown(e)) continue;
  const r = rect(e);
  if (r.x < -0.5 || r.x + r.w > innerWidth + 0.5)
    add("control-outside-window", e);
  let scrollX = false,
    scrollY = false;
  for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
    const s = getComputedStyle(p),
      pr = rect(p);
    // Scrollable ancestors can deliberately show a partial row at a scroll boundary.
    if (
      !scrollX &&
      ["hidden", "clip"].includes(s.overflowX) &&
      (r.x < pr.x - 1 || r.x + r.w > pr.x + pr.w + 1)
    )
      add("control-clipped-x", e, p);
    if (
      !scrollY &&
      ["hidden", "clip"].includes(s.overflowY) &&
      (r.y < pr.y - 1 || r.y + r.h > pr.y + pr.h + 1)
    )
      add("control-clipped-y", e, p);
    scrollX ||= ["auto", "scroll"].includes(s.overflowX);
    scrollY ||= ["auto", "scroll"].includes(s.overflowY);
    if (p.matches("dialog[open]")) break;
  }
}
const glyphs = [];
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
while (walker.nextNode()) {
  const n = walker.currentNode,
    e = n.parentElement;
  if (
    !n.textContent.trim() ||
    !shown(e) ||
    e.closest("script,style,svg,textarea,option")
  )
    continue;
  const range = document.createRange();
  range.selectNodeContents(n);
  for (const r of range.getClientRects()) {
    if (
      r.width < 1 ||
      r.height < 1 ||
      r.bottom < 0 ||
      r.top > innerHeight ||
      r.right < 0 ||
      r.left > innerWidth
    )
      continue;
    let clip = { x: r.x, y: r.y, w: r.width, h: r.height };
    for (let p = e; p; p = p.parentElement) {
      const s = getComputedStyle(p),
        pr = rect(p);
      if (s.overflowX !== "visible") {
        const x = Math.max(clip.x, pr.x);
        clip.w = Math.min(clip.x + clip.w, pr.x + pr.w) - x;
        clip.x = x;
      }
      if (s.overflowY !== "visible") {
        const y = Math.max(clip.y, pr.y);
        clip.h = Math.min(clip.y + clip.h, pr.y + pr.h) - y;
        clip.y = y;
      }
      if (p.matches("dialog[open]")) break;
    }
    if (clip.w > 1 && clip.h > 1)
      glyphs.push({
        e,
        n,
        r: clip,
        context:
          e.closest(
            "dialog,[role=dialog],[role=menu],[role=listbox],.notice,.banner,main,aside",
          ) || document.body,
      });
  }
}
for (let i = 0; i < glyphs.length; i++)
  for (let j = i + 1; j < glyphs.length; j++) {
    const a = glyphs[i],
      b = glyphs[j];
    if (a.n === b.n || a.context !== b.context) continue;
    if (overlap(a.r, b.r))
      add("text-intersection", a.e, b.e, {
        text: a.n.textContent.trim(),
        otherText: b.n.textContent.trim(),
        textRect: a.r,
        otherTextRect: b.r,
      });
  }
return {
  issues,
  cards: cards.length,
  textFragments: glyphs.length,
  width: innerWidth,
  height: innerHeight,
};
