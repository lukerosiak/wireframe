import { test } from "node:test";
import assert from "node:assert/strict";
import { excerptParts, HL_CLOSE, HL_OPEN, matchOffset, queryWords } from "./search.ts";

const mark = (s: string) => `${HL_OPEN}${s}${HL_CLOSE}`;

test("splits an excerpt into plain and matched runs", () => {
  const parts = excerptParts(`…the ${mark("Brookstreet")} Group filed ${mark("twice")}.`);
  assert.deepEqual(parts, [
    { text: "…the ", hit: false },
    { text: "Brookstreet", hit: true },
    { text: " Group filed ", hit: false },
    { text: "twice", hit: true },
    { text: ".", hit: false },
  ]);
});

test("an excerpt with no match is one plain run", () => {
  assert.deepEqual(excerptParts("nothing marked here"), [{ text: "nothing marked here", hit: false }]);
  assert.deepEqual(excerptParts(""), []);
});

test("a marker cut off mid-match is dropped, not shown", () => {
  const parts = excerptParts(`a ${HL_OPEN}truncated`);
  assert.deepEqual(parts, [{ text: "a truncated", hit: false }]);
  assert.ok(!parts.some((p) => p.text.includes(HL_OPEN)));
});

test("markup in a topic stays text", () => {
  // The backend never sends HTML, so an excerpt containing some is just text.
  const parts = excerptParts(`<script>alert(1)</script> ${mark("hit")}`);
  assert.equal(parts[0].text, "<script>alert(1)</script> ");
  assert.equal(parts[0].hit, false);
});

test("query words drop quotes and blanks", () => {
  assert.deepEqual(queryWords('  "court filings"   subpoena '), ["court", "filings", "subpoena"]);
  assert.deepEqual(queryWords('  ""  '), []);
});

test("finds where to jump to in the body", () => {
  const body = "Opening line.\nThe Brookstreet Group filed twice.";
  assert.equal(matchOffset(body, "brookstreet"), 18);
  assert.equal(matchOffset(body, "missing brookstreet"), 18, "falls back to a word that is there");
  assert.equal(matchOffset(body, "absent"), null);
  assert.equal(matchOffset(body, "   "), null);
});
