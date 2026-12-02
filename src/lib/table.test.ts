import { test } from "node:test";
import assert from "node:assert/strict";
import { isDelimiterRow, parseTable } from "./table.ts";

test("parses a table with alignments", () => {
  const t = parseTable(["| A | B | C |", "|:--|:-:|--:|", "| 1 | 2 | 3 |"])!;
  assert.deepEqual(t.header, ["A", "B", "C"]);
  assert.deepEqual(t.align, ["left", "center", "right"]);
  assert.deepEqual(t.rows, [["1", "2", "3"]]);
});

test("needs a delimiter row to be a table", () => {
  assert.equal(parseTable(["| A | B |", "| 1 | 2 |"]), null);
  assert.equal(parseTable(["just | a pipe"]), null);
});

test("works without outer pipes", () => {
  const t = parseTable(["A | B", "--- | ---", "1 | 2"])!;
  assert.deepEqual(t.header, ["A", "B"]);
  assert.deepEqual(t.rows, [["1", "2"]]);
});

test("an escaped pipe stays inside its cell", () => {
  const t = parseTable(["| A | B |", "|---|---|", "| a \\| b | c |"])!;
  assert.deepEqual(t.rows, [["a | b", "c"]]);
});

test("ragged rows are kept as they are", () => {
  const t = parseTable(["| A | B |", "|---|---|", "| only |"])!;
  assert.deepEqual(t.rows, [["only"]]);
});

test("blank lines between rows don't break the table", () => {
  const t = parseTable(["| A | B |", "", "|---|---|", "", "| 1 | 2 |"])!;
  assert.deepEqual(t.header, ["A", "B"]);
  assert.deepEqual(t.rows, [["1", "2"]]);
});

test("escaped hyphens still make a delimiter row", () => {
  assert.ok(isDelimiterRow("| \\------ | \\------ |"));
  assert.ok(isDelimiterRow("|---|:--:|--:|"));
  assert.ok(!isDelimiterRow("| a | b |"));
  assert.ok(!isDelimiterRow("| - | b |"));
});

// The shape a converter produces from an HTML table: blank lines between
// every row and backslash-escaped hyphens in the delimiter.
test("a converted HTML table parses", () => {
  const t = parseTable([
    "| Parcel Number35-034-212-000-0000 | Owner NameBROOKSTREET GROUP LLC | MailingBROOKSTREET GROUP LLC |",
    "",
    "| \\------------------------------------ | \\-------------------------- | \\-------------------------- |",
    "",
    "| Tax Year2026Toggle Tax Year Dropdown | | |",
    "",
    "| Property ClassC01 - OFFICE | NeighborhoodC3505 - Commercial park | Site Address85 SHANNON DR |",
  ])!;
  assert.equal(t.header.length, 3);
  assert.equal(t.header[0], "Parcel Number35-034-212-000-0000");
  assert.deepEqual(t.align, ["left", "left", "left"]);
  assert.deepEqual(t.rows, [
    ["Tax Year2026Toggle Tax Year Dropdown", "", ""],
    ["Property ClassC01 - OFFICE", "NeighborhoodC3505 - Commercial park", "Site Address85 SHANNON DR"],
  ]);
});
