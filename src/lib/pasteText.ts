// Deciding whether pasted content is *already* Markdown.
//
// Most apps put two flavours on the clipboard: `text/html` and `text/plain`.
// Converting the HTML with turndown is right when the HTML carries real
// formatting (<strong>, <h2>, a list). It's wrong when the HTML is only a
// styled copy of plain text — copying `**bold**` out of a terminal, a code
// block or a Markdown editor — because turndown escapes the syntax and the
// paste arrives as `\*\*bold\*\*`.

/** Markdown syntax that would be escaped if run through turndown. */
const MARKDOWN = [
  /(\*\*|__)\S[\s\S]*?\1/, // bold
  /(^|\s)[*_]\S[\s\S]*?[*_](\s|$)/, // italic
  /~~\S[\s\S]*?~~/, // strikethrough
  /`[^`\n]+`/, // inline code
  /^```/m, // fenced code
  /^#{1,6}\s/m, // heading
  /^\s*[-*+]\s+\S/m, // bullet list
  /^\s*\d+\.\s+\S/m, // numbered list
  /^\s*>\s/m, // quote
  /\[[^\]\n]*\]\([^)\n]*\)/, // link
  /!\[[^\]\n]*\]\([^)\n]*\)/, // image
  /^\s*\|.*\|\s*$/m, // table row
  /\[\^[^\]\n]+\]/, // footnote
];

/** Does this text use Markdown syntax that pasting must not mangle? */
export function looksLikeMarkdown(text: string): boolean {
  return MARKDOWN.some((re) => re.test(text));
}

const squash = (s: string) => s.replace(/\s+/g, " ").trim();

/**
 * True when the HTML flavour adds nothing the plain text doesn't already
 * say, so the plain text can be pasted verbatim.
 *
 * `htmlText` is the HTML's rendered text content. If the two match, any
 * elements in the HTML were styling only — real formatting would have left
 * its marks in the text (`<strong>x</strong>` renders as `x`, while the
 * plain flavour of genuinely-Markdown content would read `**x**`).
 */
export function htmlIsJustText(htmlText: string, plain: string): boolean {
  return squash(htmlText) === squash(plain);
}

/**
 * Should the plain-text flavour win over converting the HTML? Only when the
 * text is already Markdown *and* the HTML has nothing more to offer.
 */
export function preferPlainText(htmlText: string, plain: string): boolean {
  return !!plain.trim() && looksLikeMarkdown(plain) && htmlIsJustText(htmlText, plain);
}
