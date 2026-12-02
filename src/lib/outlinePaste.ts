// Pasted Markdown that contains headings becomes sub-topics, so pasting a
// document reproduces its structure (ARCHITECTURE.md → "Pasting"). Heading
// levels are relative: the shallowest heading in the paste becomes a direct
// sub-topic of the topic pasted into.

export interface PastedSection {
  /** 1 = a direct sub-topic of the topic being pasted into. */
  level: number;
  title: string;
  body: string;
}

export interface PastedOutline {
  /** Text before the first heading; stays in the topic pasted into. */
  lead: string;
  sections: PastedSection[];
}

const HEADING = /^(#{1,6})\s+(.*)$/;
const FENCE = /^\s*(```|~~~)/;

/**
 * Split pasted Markdown at its headings. Returns null when there are none —
 * the caller then pastes it as ordinary text. Headings inside fenced code
 * blocks are left alone.
 */
export function splitPastedOutline(md: string): PastedOutline | null {
  const lines = md.replace(/\r\n?/g, "\n").split("\n");
  const heads: { i: number; level: number; title: string }[] = [];
  let fence: string | null = null;

  for (let i = 0; i < lines.length; i++) {
    const f = FENCE.exec(lines[i]);
    if (f) {
      if (!fence) fence = f[1];
      else if (f[1] === fence) fence = null;
      continue;
    }
    if (fence) continue;
    const m = HEADING.exec(lines[i]);
    if (m && m[2].trim()) heads.push({ i, level: m[1].length, title: m[2].trim() });
  }
  if (!heads.length) return null;

  const min = Math.min(...heads.map((h) => h.level));
  const lead = lines.slice(0, heads[0].i).join("\n").replace(/\s+$/, "");
  const sections = heads.map((h, k) => {
    const end = k + 1 < heads.length ? heads[k + 1].i : lines.length;
    const body = lines
      .slice(h.i + 1, end)
      .join("\n")
      .replace(/^\n+/, "")
      .replace(/\s+$/, "");
    return { level: h.level - min + 1, title: h.title, body: body ? `${body}\n` : "" };
  });
  return { lead, sections };
}
