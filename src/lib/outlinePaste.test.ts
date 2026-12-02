import { test } from "node:test";
import assert from "node:assert/strict";
import { splitPastedOutline } from "./outlinePaste.ts";

test("plain text without headings pastes as text", () => {
  assert.equal(splitPastedOutline("Just a paragraph.\n\nAnd another."), null);
});

test("levels are relative to the shallowest heading", () => {
  const out = splitPastedOutline("## A\ntext a\n\n### B\ntext b\n\n## C\n")!;
  assert.equal(out.lead, "");
  assert.deepEqual(
    out.sections.map((s) => [s.level, s.title]),
    [
      [1, "A"],
      [2, "B"],
      [1, "C"],
    ],
  );
  assert.equal(out.sections[0].body, "text a\n");
  assert.equal(out.sections[2].body, "");
});

test("text before the first heading stays behind as lead", () => {
  const out = splitPastedOutline("Intro line.\n\n# One\nbody\n")!;
  assert.equal(out.lead, "Intro line.");
  assert.deepEqual(out.sections, [{ level: 1, title: "One", body: "body\n" }]);
});

test("headings inside fenced code are not headings", () => {
  const out = splitPastedOutline("# Real\n\n```\n# not a heading\n```\n\ntail\n")!;
  assert.equal(out.sections.length, 1);
  assert.equal(out.sections[0].title, "Real");
  assert.match(out.sections[0].body, /# not a heading/);
});

test("a hash with no text is not a heading", () => {
  assert.equal(splitPastedOutline("#\n#    \nplain"), null);
});
