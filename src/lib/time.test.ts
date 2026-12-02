import { test } from "node:test";
import assert from "node:assert/strict";
import { parseStamp, timeAgo } from "./time.ts";

const NOW = new Date("2026-11-26T12:00:00Z");
const ago = (stamp: string) => timeAgo(stamp, NOW);

test("parses the stamps the backend writes", () => {
  assert.equal(parseStamp("2026-11-26T05:50:01Z")?.toISOString(), "2026-11-26T05:50:01.000Z");
  assert.equal(parseStamp("not a time"), null);
});

test("says how long ago in words", () => {
  assert.equal(ago("2026-11-26T11:59:30Z"), "just now");
  assert.equal(ago("2026-11-26T11:48:00Z"), "12 minutes ago");
  assert.equal(ago("2026-11-26T11:00:00Z"), "1 hour ago");
  assert.equal(ago("2026-11-26T09:00:00Z"), "3 hours ago");
  assert.equal(ago("2026-11-25T11:00:00Z"), "1 day ago");
  assert.equal(ago("2026-11-23T12:00:00Z"), "3 days ago");
});

test("falls back to a date beyond a week", () => {
  const old = ago("2026-09-01T12:00:00Z");
  assert.ok(!old.includes("ago"), `expected a date, got ${old}`);
  assert.ok(old.includes("2026"));
});

test("a stamp from a machine whose clock is ahead reads as now", () => {
  assert.equal(ago("2026-11-26T12:00:30Z"), "just now");
});

test("an unparseable stamp is shown as it is", () => {
  assert.equal(ago("whenever"), "whenever");
});
