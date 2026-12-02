import { test } from "node:test";
import assert from "node:assert/strict";
import { linkAround, linkMarkdown, mapPos, toggleEmphasis, type Edit } from "./format.ts";

/** Apply an edit; `[` and `]` in the result mark the new selection. */
function apply(doc: string, e: Edit): string {
  let out = doc;
  for (const c of [...e.changes].reverse()) out = out.slice(0, c.from) + c.insert + out.slice(c.to);
  const [a, b] = [Math.min(e.anchor, e.head), Math.max(e.anchor, e.head)];
  return `${out.slice(0, a)}[${out.slice(a, b)}]${out.slice(b)}`;
}

/** Run on `doc` with the selection written as `[…]` (or a lone `|` cursor). */
function run(marked: string, kind: "bold" | "italic") {
  const cursor = marked.indexOf("|");
  if (cursor >= 0) {
    const doc = marked.replace("|", "");
    return apply(doc, toggleEmphasis(doc, cursor, cursor, kind));
  }
  const from = marked.indexOf("[");
  const to = marked.indexOf("]") - 1;
  const doc = marked.replace("[", "").replace("]", "");
  return apply(doc, toggleEmphasis(doc, from, to, kind));
}

test("bold wraps the selection and keeps it selected", () => {
  assert.equal(run("the [quick] fox", "bold"), "the **[quick]** fox");
});

test("bold off when the marks are just outside the selection", () => {
  assert.equal(run("the **[quick]** fox", "bold"), "the [quick] fox");
});

test("bold off when the selection includes the marks", () => {
  assert.equal(run("the [**quick**] fox", "bold"), "the [quick] fox");
});

test("an empty cursor works on the word under it", () => {
  assert.equal(run("the qu|ick fox", "bold"), "the **qu[]ick** fox");
  assert.equal(run("the **qu|ick** fox", "bold"), "the qu[]ick fox");
});

test("an empty cursor outside any word leaves marks to type between", () => {
  assert.equal(run("end. |", "italic"), "end. *[]*");
});

test("italic is a single star, and isn't fooled by bold", () => {
  assert.equal(run("a [b] c", "italic"), "a *[b]* c");
  assert.equal(run("a *[b]* c", "italic"), "a [b] c");
  // Bold text: Ctrl-I adds italic rather than eating half the bold marks.
  assert.equal(run("a **[b]** c", "italic"), "a ***[b]*** c");
  assert.equal(run("a ***[b]*** c", "italic"), "a **[b]** c");
  assert.equal(run("a ***[b]*** c", "bold"), "a *[b]* c");
});

test("underscore emphasis is recognised for removal", () => {
  assert.equal(run("a _[b]_ c", "italic"), "a [b] c");
  assert.equal(run("a __[b]__ c", "bold"), "a [b] c");
});

test("whitespace at the ends of the selection stays outside the marks", () => {
  assert.equal(run("a[ word ]b", "bold"), "a **[word]** b");
});

test("mapPos follows insertions and deletions", () => {
  const changes = [
    { from: 2, to: 2, insert: "**" },
    { from: 5, to: 7, insert: "" },
  ];
  assert.equal(mapPos(changes, 0), 0);
  assert.equal(mapPos(changes, 3), 5);
  assert.equal(mapPos(changes, 6), 7);
  assert.equal(mapPos(changes, 9), 9);
});

test("finds the link around the cursor, not an image", () => {
  const doc = "see [the filing](https://sec.gov/x) and ![pic](images/a.png)";
  assert.deepEqual(linkAround(doc, 8), { from: 4, to: 35, text: "the filing", url: "https://sec.gov/x" });
  assert.equal(linkAround(doc, 45), null);
  assert.equal(linkAround(doc, 1), null);
});

test("link markdown escapes the text and the URL", () => {
  assert.equal(linkMarkdown("a [b] c", "https://x.com/a b(c)"), "[a \\[b\\] c](https://x.com/a%20b%28c%29)");
  const doc = linkMarkdown("a [b] c", "u");
  assert.equal(linkAround(doc, 2)?.text, "a [b] c");
});
