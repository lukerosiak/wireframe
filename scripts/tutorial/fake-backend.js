// A stand-in for the Rust backend, injected into the page before the app
// loads (see shoot.mjs), so the tutorial's screenshots show the real UI with
// a small, made-up investigation in it. Every name, company and address here
// is fictional.
//
// It answers the commands the frontend calls (src/lib/api.ts) from memory.
// Saves are kept in memory and forgotten on reload.

(() => {
  const ROOT = "/Users/demo/Larkspur";
  const DIR = `${ROOT}/wireframe`;
  const VAULT = { root: ROOT, dir: DIR, name: "Larkspur" };

  const t = (id, parent, pos, title, body = "", kind = "topic", extra = []) => ({
    id, parent, pos, title, kind, body, extra, created: null, modified: null,
  });

  const topics = [
    t(
      "t_lark", null, "a", "Larkspur Holdings",
      [
        "An investigation into **Larkspur Holdings**, a property company registered in 2019, and the businesses around it.",
        "",
        "Its website calls it a *family office* ([larkspur-holdings.example](https://larkspur-holdings.example)). Its filings tell a different story.[^1]",
        "",
        "@doc(d_annual)",
        "",
        "[^1]: Annual report 2024, p. 12: revenue up sevenfold in two years.",
      ].join("\n"),
    ),
    t("t_people", "t_lark", "a", "People", "Officers, and the people connected to them."),
    t(
      "t_dana", "t_people", "a", "Dana Whitfield",
      [
        "Chief executive since 2021. Before that she ran *Bramble Logistics*, which still shares an address with Larkspur.",
        "@ref(t_bramble)",
        "@ref(t_pell)",
        "Told us in March she had “no role” in the Pell Street purchase. The deed says otherwise.",
      ].join("\n"),
    ),
    t("t_marcus", "t_people", "b", "Marcus Oyelaran", "Company secretary. Signed the 2024 accounts.\n@ref(t_lark_llc)"),
    t("t_cos", "t_lark", "b", "Companies", "Everything registered to the group, current and dissolved."),
    t(
      "t_lark_llc", "t_cos", "a", "Larkspur Holdings LLC",
      [
        "Registered in 2019. Two directors, one shareholder.",
        "",
        "| Year | Revenue | Directors |",
        "| --- | --- | --- |",
        "| 2022 | £1.2m | 2 |",
        "| 2023 | £3.9m | 2 |",
        "| 2024 | £8.4m | 3 |",
      ].join("\n"),
    ),
    t("t_bramble", "t_cos", "b", "Bramble Logistics", "Freight company. Dissolved in 2023, but its trading address is still **14 Pell Street**."),
    t(
      "t_pell", "t_lark", "c", "14 Pell Street",
      [
        "Bought in 2022 for £2.1m through a holding company.",
        '![Front of 14 Pell Street, March 2026](images/pell-street.svg "Source: https://example.com/photos/pell-street")',
        "@doc(d_deed)",
        "Neighbours say the ground floor has been empty since the sale.",
      ].join("\n"),
    ),
    t(
      "t_timeline", "t_lark", "d", "Timeline",
      [
        "- **2019** — Larkspur Holdings LLC registered",
        "- **2021** — Dana Whitfield becomes chief executive",
        "- **2022** — 14 Pell Street bought",
        "- **2023** — Bramble Logistics dissolved",
      ].join("\n"),
    ),
    t(
      "t_leads", null, "b", "Leads to follow up",
      [
        "In order:",
        "",
        "1. Ask the land registry for the 2022 transfer",
        "2. Find the third director",
        "3. Check the register again: [\\[Companies House\\]](https://example.com/larkspur)",
        "",
        "From the neighbour at no. 12, by phone:",
        "",
        "> Nobody has used the shop since they bought it.",
        "> A van comes on Tuesdays.",
        "",
        "- ~~Visit the shop~~ (done, 4 March)",
        "- Transfer reference: `PSN-2022-0117`",
        "  - ask for the plan attached to it",
        "",
        "---",
        "",
        "*Last checked 28 November.*",
      ].join("\n"),
    ),
    t("documents", null, "zz", "Documents", "", "system"),
    t("f_filings", "documents", "0filings", "Filings", "", "folder"),
    t("d_annual", "f_filings", "1larkspur-annual-report-2024.pdf", "larkspur-annual-report-2024.pdf", "", "document", [["file", "Filings/larkspur-annual-report-2024.pdf"]]),
    t("d_deed", "f_filings", "1pell-street-deed.pdf", "pell-street-deed.pdf", "", "document", [["file", "Filings/pell-street-deed.pdf"]]),
    t("d_notes", "documents", "1interview-notes.txt", "interview-notes.txt", "", "document", [["file", "interview-notes.txt"]]),
  ];
  const byId = new Map(topics.map((x) => [x.id, x]));

  const docText = {
    d_annual:
      "LARKSPUR HOLDINGS LLC\nANNUAL REPORT AND ACCOUNTS 2024\n\nDirectors' report\n\nThe directors present their report for the year ended 31 December 2024. Turnover rose to £8.4m (2023: £3.9m), driven by rental income from the Pell Street property and management fees charged to related parties...",
    d_deed: "TRANSFER OF WHOLE OF REGISTERED TITLE\n\nProperty: 14 Pell Street\nTransferor: ...\nTransferee: Pell Street Nominees Ltd\nSigned on behalf of the transferee by Dana Whitfield, director...",
    d_notes: "Interview notes, 12 March. D.W. said she had no role in the Pell Street purchase...",
  };

  // A drawn "photo" for the image card: a terraced shopfront.
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400" viewBox="0 0 640 400">
    <defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9fbfdc"/><stop offset="1" stop-color="#dfe9f2"/></linearGradient></defs>
    <rect width="640" height="400" fill="url(#sky)"/>
    <rect x="40" y="70" width="170" height="300" fill="#b9a58c"/><rect x="430" y="90" width="180" height="280" fill="#a8b2a0"/>
    <rect x="200" y="40" width="240" height="330" fill="#8f5e4a"/>
    <rect x="200" y="30" width="240" height="16" fill="#6e4636"/>
    ${[0, 1, 2].map((r) => [0, 1, 2].map((c) => `<rect x="${222 + c * 72}" y="${70 + r * 62}" width="50" height="42" fill="#d8e3ea" stroke="#f3efe6" stroke-width="5"/>`).join("")).join("")}
    <rect x="200" y="262" width="240" height="108" fill="#3d4a52"/>
    <rect x="214" y="276" width="130" height="80" fill="#55636b" stroke="#c9c2b0" stroke-width="4"/>
    <rect x="360" y="276" width="62" height="94" fill="#2a2f33" stroke="#c9c2b0" stroke-width="4"/>
    <text x="391" y="268" font-family="Georgia, serif" font-size="18" fill="#f3efe6" text-anchor="middle">14</text>
    <text x="279" y="322" font-family="Helvetica, sans-serif" font-size="13" fill="#c9c2b0" text-anchor="middle">TO LET</text>
    ${[60, 110, 160].map((x) => `<rect x="${x}" y="110" width="30" height="40" fill="#e9eef1"/>`).join("")}
    ${[455, 515, 575].map((x) => `<rect x="${x}" y="130" width="26" height="40" fill="#e9eef1"/>`).join("")}
    <rect y="370" width="640" height="30" fill="#7c7f80"/>
  </svg>`;
  const imageUrl = `data:image/svg+xml;base64,${btoa(svg)}`;

  const REF = /^\s*@(ref|doc)\(([A-Za-z0-9_-]+)\)\s*$/;
  const refs = () =>
    topics.flatMap((x) =>
      x.body.split("\n").flatMap((line) => {
        const m = REF.exec(line);
        return m ? [{ from: x.id, kind: m[1], to: m[2] }] : [];
      }),
    );

  const outline = () =>
    [...topics]
      .sort((a, b) => (a.parent ?? "").localeCompare(b.parent ?? "") || a.pos.localeCompare(b.pos))
      .map(({ id, parent, pos, title, kind }) => ({ id, parent, pos, title, kind }));

  const HL_OPEN = "\u{e000}";
  const HL_CLOSE = "\u{e001}";
  function search({ query }) {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    const hits = [];
    for (const x of topics) {
      const text = x.kind === "document" ? (docText[x.id] ?? "") : x.body.replace(/^@(ref|doc)\(.*\)$/gm, "");
      const hay = `${x.title}\n${text}`.toLowerCase();
      if (!words.every((w) => hay.includes(w))) continue;
      const at = Math.max(0, text.toLowerCase().indexOf(words[0]));
      let excerpt = text.slice(Math.max(0, at - 40), at + 80).replace(/\s+/g, " ");
      for (const w of words)
        excerpt = excerpt.replace(new RegExp(w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi"), (m) => HL_OPEN + m + HL_CLOSE);
      hits.push({ id: x.id, title: x.title, kind: x.kind, excerpt: (at > 40 ? "…" : "") + excerpt + "…", title_hit: hay.indexOf(words[0]) < x.title.length });
    }
    return hits.sort((a, b) => Number(b.title_hit) - Number(a.title_hit));
  }

  const handlers = {
    // `__FAKE_FIRST_RUN`: as if no folder had ever been chosen.
    last_vault: () => (window.__FAKE_FIRST_RUN ? null : VAULT),
    open_vault: () => VAULT,
    outline,
    references: refs,
    read_topic: ({ id }) => byId.get(id),
    read_topics: ({ ids }) => ids.map((id) => byId.get(id)).filter(Boolean),
    save_topic: ({ id, title, body }) => {
      const x = byId.get(id);
      Object.assign(x, { title, body });
      return x;
    },
    list_conflicts: () => [],
    scan_docs: () => [],
    extract_docs: () => [],
    rescan: () => [],
    search,
    read_image: () => imageUrl,
    document_text: ({ id }) => docText[id] ?? null,
    export_formats: () => [],
    history_list: () => [],
  };

  // ---- Tauri's IPC, as @tauri-apps/api/mocks sets it up -------------------
  const callbacks = new Map();
  let nextId = 1;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback(cb, once) {
      const id = nextId++;
      callbacks.set(id, (data) => {
        if (once) callbacks.delete(id);
        return cb && cb(data);
      });
      return id;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    runCallback: (id, data) => callbacks.get(id)?.(data),
    callbacks,
    convertFileSrc: (p) => p,
    async invoke(cmd, args = {}) {
      if (cmd.startsWith("plugin:event|")) return nextId++;
      if (cmd.startsWith("plugin:")) return null;
      const h = handlers[cmd];
      if (!h) {
        console.warn(`fake backend: no handler for ${cmd}`);
        throw new Error(`not available in the demo: ${cmd}`);
      }
      return structuredClone(h(args));
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  /** For scripts checking what the app saved. */
  window.__fake = { topic: (id) => structuredClone(byId.get(id)) };
})();
