import { test } from "node:test";
import assert from "node:assert/strict";
import { htmlIsJustText, looksLikeMarkdown, preferPlainText } from "./pasteText.ts";

test("recognises Markdown syntax", () => {
  for (const md of [
    "a **bold** claim",
    "an _italic_ aside",
    "~~struck~~",
    "`code`",
    "# Heading",
    "- a bullet",
    "1. first",
    "> quoted",
    "[link](https://example.com)",
    "![alt](images/x.png)",
    "| a | b |",
    "a claim[^1]",
    "```\nfenced\n```",
  ]) {
    assert.ok(looksLikeMarkdown(md), `should look like Markdown: ${md}`);
  }
});

test("plain prose is not Markdown", () => {
  for (const text of [
    "Just a sentence about the 2026 filings.",
    "No syntax here; 3 * 4 = 12 and 5 * 2 = 10.",
    "under_scored_identifier stays plain",
    "",
  ]) {
    assert.ok(!looksLikeMarkdown(text), `should be plain: ${text}`);
  }
});

test("html matching the plain text adds nothing", () => {
  assert.ok(htmlIsJustText("**bold**", "**bold**"));
  assert.ok(htmlIsJustText("  **bold**\n", "**bold**"), "whitespace differences don't count");
  assert.ok(!htmlIsJustText("bold", "**bold**"), "real formatting shows up as a difference");
});

test("plain text wins only when it is Markdown the html doesn't carry", () => {
  // Copied out of a terminal or a code block: the HTML is a styled copy.
  assert.ok(preferPlainText("**bold** claim", "**bold** claim"));
  // Copied from a rendered page: the HTML has the formatting, so convert it.
  assert.ok(!preferPlainText("bold claim", "bold claim"));
  // An app offering both flavours: turndown gets the real structure.
  assert.ok(!preferPlainText("bold claim", "**bold** claim"));
  // Nothing to paste.
  assert.ok(!preferPlainText("", "   "));
});
