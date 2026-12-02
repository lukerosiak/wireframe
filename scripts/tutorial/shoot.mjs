// Takes the tutorial's screenshots (static/tutorial/*.png) from the real UI,
// running in Chrome against the fake backend in fake-backend.js.
//
//   npm run dev            # in another terminal (serves http://localhost:1420)
//   node scripts/tutorial/shoot.mjs
//
// Re-run it after changing the UI so the tutorial keeps matching the app.

import { mkdirSync } from "node:fs";
import { launch, openApp, settle } from "./browser.mjs";

const OUT = new URL("../../static/tutorial/", import.meta.url).pathname;
mkdirSync(OUT, { recursive: true });

const browser = await launch();
const mod = async (page, key) => {
  await page.keyboard.down("Meta");
  await page.keyboard.press(key);
  await page.keyboard.up("Meta");
};
/** The bounding box of `selector`, grown by `pad` and kept on the page. */
async function around(page, selector, pad = 16, extra = {}) {
  const el = await page.$(selector);
  const b = await el.boundingBox();
  const vp = page.viewport();
  const x = Math.max(0, b.x - pad);
  const y = Math.max(0, b.y - pad);
  return {
    x,
    y,
    width: Math.min(vp.width - x, b.width + pad * 2 + (extra.width ?? 0)),
    height: Math.min(vp.height - y, b.height + pad * 2 + (extra.height ?? 0)),
  };
}
async function shot(page, name, clip) {
  // Park the pointer on the title bar so nothing shows its hover state.
  await page.mouse.move(640, 8);
  await settle(page, 300);
  await page.screenshot({ path: `${OUT}${name}.png`, ...(clip ? { clip } : {}) });
  console.log("wrote", name);
}

// 1. The whole window: outline on the left, a topic and its sub-topics.
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true, recent: ["t_bramble", "t_pell"], pinned: ["t_leads"] });
  await shot(p, "overview");
  await p.close();
}

// 2. Two panes: a person on the left, a company they're linked to on the right.
{
  const p = await openApp(browser, {
    open: "t_dana",
    right: "t_bramble",
    sidebar: true,
    recent: ["t_bramble", "t_pell", "t_lark_llc"],
    pinned: ["t_leads"],
  });
  await shot(p, "panes");
  await p.close();
}

// 3. A reference card, expanded, and the backlinks under the topic it points to.
{
  const p = await openApp(browser, { open: "t_dana", sidebar: false }, { width: 1000, height: 560 });
  const toggles = await p.$$(".cm-ref-card .disclosure");
  await toggles[0].click(); // Bramble Logistics
  await settle(p, 400);
  await shot(p, "references", await around(p, "section.block", 12));
  await p.close();
}

// 4. Filtering the outline.
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true }, { width: 1000, height: 620 });
  await p.focus(".filter input");
  await p.keyboard.type("pell");
  await shot(p, "filter", await around(p, "aside.outline", 0));
  await p.close();
}

// 5. A document's card, opened to show the text pulled out of it.
{
  const p = await openApp(browser, { open: "t_lark", sidebar: false }, { width: 1000, height: 640 });
  await p.click(".cm-ref-card .disclosure");
  await settle(p, 500);
  await shot(p, "documents", await around(p, ".cm-ref-card", 14, { height: 0 }));
  await p.close();
}

// 6. An image, with its caption linking to its source.
{
  const p = await openApp(browser, { open: "t_pell", sidebar: false }, { width: 1000, height: 700 });
  await shot(p, "image", await around(p, "section.block", 12));
  await p.close();
}

// 6b. Markdown: lists, a quote, code, strikethrough.
{
  const p = await openApp(browser, { open: "t_leads", sidebar: false }, { width: 1000, height: 700 });
  await shot(p, "markdown", await around(p, "section.block", 12));
  await p.close();
}

// 7. The footnote editor.
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true });
  const sup = await p.$(".cm-footnote-marker");
  const b = await sup.boundingBox();
  await p.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  await shot(p, "footnote");
  await p.close();
}

// 8. Search (⌘G).
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true });
  await p.click("section.block .cm-content");
  await mod(p, "g");
  await settle(p, 200);
  await p.keyboard.type("pell street");
  await shot(p, "search");
  await p.close();
}

// 9. Find in the pane (⌘F).
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true });
  await p.click("section.block .cm-content");
  await mod(p, "f");
  await settle(p, 200);
  await p.keyboard.type("bramble");
  await p.keyboard.press("Enter");
  await shot(p, "find");
  await p.close();
}

// 10. The keyboard shortcuts.
{
  const p = await openApp(browser, { open: "t_lark", sidebar: true });
  await p.click("aside.outline .bottom button:last-child");
  await shot(p, "help");
  await p.close();
}

await browser.close();
