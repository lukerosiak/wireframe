import { test } from "node:test";
import assert from "node:assert/strict";
import { findAll, step } from "./find.ts";

test("finds every occurrence, ignoring case", () => {
  assert.deepEqual(findAll("Wire transfer, WIRE fraud, rewired", "wire"), [
    { from: 0, to: 4 },
    { from: 15, to: 19 },
    { from: 29, to: 33 },
  ]);
});

test("treats the query as literal text", () => {
  assert.deepEqual(findAll("cost (est.) $5.00", "(est.)"), [{ from: 5, to: 11 }]);
  assert.deepEqual(findAll("a.c abc", "a.c"), [{ from: 0, to: 3 }]);
  assert.deepEqual(findAll("x[1] and x1", "[1]"), [{ from: 1, to: 4 }]);
});

test("an empty query finds nothing", () => {
  assert.deepEqual(findAll("anything", ""), []);
});

test("matches don't overlap", () => {
  assert.deepEqual(findAll("aaaa", "aa"), [
    { from: 0, to: 2 },
    { from: 2, to: 4 },
  ]);
});

test("offsets stay right after characters whose lower case is longer", () => {
  // "İ".toLowerCase() is two code units; offsets must still index the original.
  const text = "İstanbul office, Istanbul branch";
  const hits = findAll(text, "branch");
  assert.equal(text.slice(hits[0].from, hits[0].to), "branch");
});

test("steps through matches, wrapping both ways", () => {
  assert.equal(step(-1, 3, 1), 0);
  assert.equal(step(-1, 3, -1), 2);
  assert.equal(step(2, 3, 1), 0);
  assert.equal(step(0, 3, -1), 2);
  assert.equal(step(0, 0, 1), -1);
});
