// Marking which lines differ between two versions of a topic.
//
// Not a real diff: an investigation note is edited in place, and what the
// reader needs is "these lines are not in the other version". Matching lines
// by content (rather than by position) keeps an inserted paragraph from
// marking everything below it as changed.

export interface MarkedLine {
  text: string;
  /** This line doesn't appear in the other version (or appears fewer times). */
  changed: boolean;
}

/**
 * Split `text` into lines, marking the ones `other` doesn't have. Repeated
 * lines are matched up one for one, so three identical bullets in one
 * version and two in the other leave exactly one marked.
 */
export function lineStatus(text: string, other: string): MarkedLine[] {
  const spare = new Map<string, number>();
  for (const line of other.split("\n")) spare.set(line, (spare.get(line) ?? 0) + 1);
  return text.split("\n").map((line) => {
    const left = spare.get(line) ?? 0;
    if (left > 0) {
      spare.set(line, left - 1);
      return { text: line, changed: false };
    }
    return { text: line, changed: true };
  });
}

/** How many lines differ, for a one-line summary of a conflict. */
export function changedCount(a: string, b: string): number {
  return lineStatus(a, b).filter((l) => l.changed).length + lineStatus(b, a).filter((l) => l.changed).length;
}
