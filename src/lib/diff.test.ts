import { test } from "node:test";
import assert from "node:assert/strict";
import { changedCount, lineStatus } from "./diff.ts";

const marked = (text: string, other: string) =>
  lineStatus(text, other)
    .filter((l) => l.changed)
    .map((l) => l.text);

test("identical versions have nothing marked", () => {
  const text = "one\ntwo\nthree";
  assert.deepEqual(marked(text, text), []);
  assert.equal(changedCount(text, text), 0);
});

test("marks only the lines the other version lacks", () => {
  assert.deepEqual(marked("one\ntwo changed\nthree", "one\ntwo\nthree"), ["two changed"]);
});

test("an insertion doesn't mark everything after it", () => {
  // Matching by content, not position: only the new line is marked.
  assert.deepEqual(marked("one\nnew\ntwo\nthree", "one\ntwo\nthree"), ["new"]);
});

test("repeated lines are matched one for one", () => {
  assert.deepEqual(marked("- a\n- a\n- a", "- a\n- a"), ["- a"], "exactly one extra");
  assert.deepEqual(marked("- a\n- a", "- a\n- a\n- a"), []);
});

test("counts changes on both sides", () => {
  assert.equal(changedCount("one\ntwo", "one"), 1);
  assert.equal(changedCount("one\ntwo", "one\nother"), 2, "one dropped, one added");
});

test("an empty version marks the whole of the other", () => {
  assert.deepEqual(marked("one\ntwo", ""), ["one", "two"]);
});
