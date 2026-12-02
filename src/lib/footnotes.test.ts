import { test } from "node:test";
import assert from "node:assert/strict";
import {
  appendFootnoteDefinition,
  definitionText,
  findFootnotes,
  footnoteList,
  insertFootnoteMarker,
  removeFootnote,
  renumber,
  setDefinition,
} from "./footnotes.ts";

test("tells markers from definitions", () => {
  const body = "A claim.[^1]\n\n[^1]: Interview, Nov. 3.\n";
  const found = findFootnotes(body);
  assert.deepEqual(
    found.map((f) => [f.id, f.isDefinition]),
    [
      ["1", false],
      ["1", true],
    ],
  );
});

test("renumbers by order of first use", () => {
  const body = "First[^5] then[^2] then[^5] again.\n\n[^5]: five\n[^2]: two\n";
  assert.equal(renumber(body), "First[^1] then[^2] then[^1] again.\n\n[^1]: five\n[^2]: two\n");
});

test("renumbering is idempotent", () => {
  const body = "a[^1] b[^2]\n\n[^1]: one\n[^2]: two\n";
  assert.equal(renumber(body), body);
  assert.equal(renumber(renumber(body)), body);
});

test("leaves orphaned definitions alone", () => {
  const body = "No markers here.\n\n[^9]: stranded\n";
  assert.equal(renumber(body), body);
});

test("inserting a marker numbers it by position", () => {
  const body = "One[^1] and three[^2].\n\n[^1]: a\n[^2]: b\n";
  // Insert between the two existing markers (right after "and").
  const pos = body.indexOf(" and") + 4;
  const { body: out, number } = insertFootnoteMarker(body, pos);
  assert.equal(number, "2");
  assert.equal(out, "One[^1] and[^2] three[^3].\n\n[^1]: a\n[^3]: b\n");
});

test("inserting into an empty body gives 1", () => {
  const { body, number } = insertFootnoteMarker("", 0);
  assert.equal(number, "1");
  assert.equal(body, "[^1]");
});

test("definitions append after any existing ones", () => {
  let body = "Text.\n";
  body = appendFootnoteDefinition(body, "1", "first");
  assert.equal(body, "Text.\n\n[^1]: first\n");
  body = appendFootnoteDefinition(body, "2", "second");
  assert.equal(body, "Text.\n\n[^1]: first\n[^2]: second\n");
});

test("definition round trip", () => {
  const body = "x[^1]\n\n[^1]: first\n";
  assert.equal(definitionText(body, "1"), "first");
  assert.equal(setDefinition(body, "1", "edited"), "x[^1]\n\n[^1]: edited\n");
  assert.equal(definitionText(setDefinition(body, "2", "new"), "2"), "new");
});

test("removing a footnote renumbers the rest", () => {
  const body = "a[^1] b[^2] c[^3]\n\n[^1]: one\n[^2]: two\n[^3]: three\n";
  assert.equal(removeFootnote(body, "2"), "a[^1] b c[^2]\n\n[^1]: one\n[^2]: three\n");
});

test("lists footnotes with their text", () => {
  const body = "a[^1] b[^2]\n\n[^1]: one\n[^2]: two\n";
  assert.deepEqual(footnoteList(body), [
    { number: "1", text: "one" },
    { number: "2", text: "two" },
  ]);
});
