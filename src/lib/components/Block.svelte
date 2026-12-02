<script lang="ts">
  // One topic inside a pane: a heading (its title) and its Markdown body.
  import { onMount, tick } from "svelte";
  import type { TopicDoc } from "$lib/docs.svelte";
  import { registerBlock, type FocusTarget, type PaneId } from "$lib/focus";
  import { isMac } from "$lib/api";
  import type { PastedSection } from "$lib/outlinePaste";
  import Editor, { type Edge, type SplitRequest } from "./Editor.svelte";
  import FootnoteDialog from "./FootnoteDialog.svelte";
  import DocCard from "./DocCard.svelte";
  import Compare from "./Compare.svelte";
  import Backlinks from "./Backlinks.svelte";

  let {
    pane,
    doc,
    level,
    collapsed = false,
    subCount = 0,
    oncollapse,
    onsplit,
    onmerge,
    onprev,
    onnext,
    ontop,
    onbottom,
    onoutline,
  }: {
    pane: PaneId;
    doc: TopicDoc;
    /** 1 = the pane's root topic, 2 = its sub-topics, … */
    level: number;
    /** Body and sub-topics hidden, so a long topic can be scrolled past. */
    collapsed?: boolean;
    /** Sub-topics hidden by collapsing, for the summary line. */
    subCount?: number;
    oncollapse?: (collapsed: boolean) => void;
    onsplit: (r: SplitRequest) => void;
    /** Backspace at the start of the title: merge into the block above. */
    onmerge: () => void;
    /** Arrow up from the title. */
    onprev: () => void;
    /** Arrow down from the end of the body. */
    onnext: () => void;
    /** ⌘/Ctrl-↑: the top of the pane. */
    ontop?: () => void;
    /** ⌘/Ctrl-↓: the bottom of the pane. */
    onbottom?: () => void;
    /** Pasted Markdown headings, to become sub-topics of this one. */
    onoutline?: (sections: PastedSection[]) => void;
  } = $props();

  let titleInput = $state<HTMLInputElement>();
  let editor = $state<Editor>();
  // Documents and folders are generated from `docs/`: their title and body
  // come from the file, so they aren't edited here.
  const readonly = $derived(doc.kind === "system" || doc.kind === "document" || doc.kind === "folder");
  const isDocument = $derived(doc.kind === "document");
  /** Footnote being edited in the dialog, if any. */
  let activeFootnote = $state<string | null>(null);
  /** Showing the two versions of a topic that changed under us. */
  let comparing = $state(false);

  function focus(t: FocusTarget) {
    if (t.part === "body") {
      // The body isn't mounted while collapsed: open it, then focus.
      if (collapsed) {
        oncollapse?.(false);
        tick().then(() => editor?.focus(t.at));
        return;
      }
      return editor?.focus(t.at);
    }
    if (!titleInput) return;
    titleInput.focus();
    const p = t.at === "start" ? 0 : titleInput.value.length;
    titleInput.setSelectionRange(p, p);
    titleInput.scrollIntoView({ block: "nearest" });
  }

  onMount(() => registerBlock(pane, doc.id, { focus }));

  const MAX_TITLE = 300;

  /**
   * Pasting several lines (or a long passage) into a title: the first line
   * becomes the title and the rest goes to the top of the body.
   */
  function titlePaste(e: ClipboardEvent) {
    const text = e.clipboardData?.getData("text/plain") ?? "";
    const lines = text.replace(/\r\n?/g, "\n").split("\n");
    const first = lines.findIndex((l) => l.trim());
    if (first < 0) return;
    const head = lines[first].trim();
    const rest = lines.slice(first + 1).join("\n").replace(/^\s*\n/, "").replace(/\s+$/, "");
    if (!rest && head.length <= MAX_TITLE) return; // ordinary paste
    e.preventDefault();
    const el = e.currentTarget as HTMLInputElement;
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? start;
    let title = el.value.slice(0, start) + head + el.value.slice(end);
    let overflow = "";
    if (title.length > MAX_TITLE) {
      const cut = title.lastIndexOf(" ", MAX_TITLE) > MAX_TITLE / 2 ? title.lastIndexOf(" ", MAX_TITLE) : MAX_TITLE;
      overflow = title.slice(cut).trim();
      title = title.slice(0, cut).trim();
    }
    const moved = [overflow, rest].filter(Boolean).join("\n\n");
    doc.edit({ title, body: moved + (doc.body.trim() ? `\n\n${doc.body}` : "\n") });
    focus({ part: "body", at: "start" });
  }

  function titleKeydown(e: KeyboardEvent) {
    const el = e.currentTarget as HTMLInputElement;
    const atStart = el.selectionStart === 0 && el.selectionEnd === 0;
    const mod = (isMac ? e.metaKey : e.ctrlKey) && !e.shiftKey && !e.altKey;
    if (mod && (e.key === "ArrowDown" || e.key === "End")) {
      e.preventDefault();
      onbottom?.();
    } else if (mod && (e.key === "ArrowUp" || e.key === "Home")) {
      e.preventDefault();
      ontop?.();
    } else if (e.key === "Enter" && !readonly && (el.selectionEnd ?? 0) < el.value.length) {
      // Enter in the middle of a title (e.g. a long one just pasted): the
      // title ends at the cursor and the rest moves to the top of the body.
      e.preventDefault();
      const start = el.selectionStart ?? 0;
      const title = el.value.slice(0, start).trimEnd();
      const rest = el.value.slice(el.selectionEnd ?? start).trim();
      doc.edit({ title, body: rest + (doc.body.trim() ? `\n\n${doc.body}` : "\n") });
      focus({ part: "body", at: "start" });
    } else if (e.key === "Enter" || e.key === "ArrowDown") {
      e.preventDefault();
      focus({ part: "body", at: "start" });
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      onprev();
    } else if (e.key === "Backspace" && atStart && level > 1 && !readonly) {
      e.preventDefault();
      onmerge();
    }
  }

  function edge(e: Edge) {
    if (e === "bottom") onbottom?.();
    else if (e === "top") ontop?.();
    else if (e === "down") onnext();
    else focus({ part: "title", at: "end" }); // up / backspace at start
  }

  /** What a collapsed block hides, e.g. "12 lines · 3 sub-topics". */
  const summary = $derived.by(() => {
    const lines = doc.body.trim() ? doc.body.trim().split("\n").length : 0;
    const parts = [];
    if (lines) parts.push(`${lines} line${lines > 1 ? "s" : ""}`);
    if (subCount) parts.push(`${subCount} sub-topic${subCount > 1 ? "s" : ""}`);
    return parts.length ? `… ${parts.join(" · ")}` : "… empty";
  });
</script>

<section class="block" class:root={level === 1} data-id={doc.id}>
  <div class="heading">
    <button
      class="disclosure"
      tabindex="-1"
      title={collapsed ? "Expand topic" : "Collapse topic"}
      aria-label={collapsed ? "Expand topic" : "Collapse topic"}
      aria-expanded={!collapsed}
      onclick={() => oncollapse?.(!collapsed)}>{collapsed ? "▸" : "▾"}</button
    >
    <span class="hashes" aria-hidden="true">{"#".repeat(level)}</span>
    <input
      bind:this={titleInput}
      value={doc.title}
      oninput={(e) => doc.edit({ title: e.currentTarget.value })}
      onkeydown={titleKeydown}
      onpaste={titlePaste}
      maxlength={MAX_TITLE}
      placeholder="Untitled"
      spellcheck="false"
      {readonly}
    />
  </div>
  {#if doc.error}<p class="error">{doc.error}</p>{/if}
  {#if doc.conflict}
    <!-- Autosave is paused for this topic until one version is chosen. -->
    <div class="conflict">
      <span>This topic also changed on another machine.</span>
      <button onclick={() => doc.keepMine()}>Keep mine</button>
      <button onclick={() => doc.takeTheirs()}>Take theirs</button>
      <button onclick={() => (comparing = true)}>Compare…</button>
    </div>
  {/if}
  {#if collapsed}
    <button class="summary" onclick={() => oncollapse?.(false)}>
      {summary}
    </button>
  {:else if isDocument}
    <DocCard id={doc.id} />
  {:else}
    <Editor
      bind:this={editor}
      value={doc.body}
      {readonly}
      onchange={(body) => doc.edit({ body })}
      {onsplit}
      onedge={edge}
      onfootnote={(n) => (activeFootnote = n)}
      {onoutline}
    />
  {/if}
  {#if !collapsed}<Backlinks id={doc.id} />{/if}
</section>

{#if activeFootnote}
  <FootnoteDialog
    {doc}
    number={activeFootnote}
    onpick={(n) => (activeFootnote = n)}
    onclose={() => ((activeFootnote = null), editor?.refocus())}
  />
{/if}

{#if comparing && doc.conflict}
  <Compare
    label="From the other machine"
    mine={{ title: doc.title, body: doc.body }}
    theirs={doc.conflict}
    onkeepmine={() => {
      doc.keepMine();
      comparing = false;
    }}
    onkeeptheirs={() => {
      doc.takeTheirs();
      comparing = false;
    }}
    onclose={() => (comparing = false)}
  />
{/if}

<style>
  .conflict {
    display: flex;
    align-items: center;
    gap: 0.8ch;
    flex-wrap: wrap;
    margin: 0.3rem 0;
    padding: 0.35rem 0.6rem;
    border: 1px solid var(--accent);
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    font-size: 0.85em;
  }
  .conflict button {
    font: inherit;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--fg);
    border-radius: 3px;
    padding: 0.1rem 0.6rem;
    cursor: pointer;
  }
  .conflict button:hover { border-color: var(--accent); }
  .block { margin-top: 1.6rem; }
  .block.root { margin-top: 0; }
  .heading {
    display: flex;
    align-items: baseline;
    gap: 0.6ch;
    margin-bottom: 0.35rem;
  }
  .hashes {
    color: var(--fg-muted);
    opacity: 0.6;
    flex-shrink: 0;
    font-weight: 400;
  }
  .disclosure {
    font: inherit;
    font-size: 1.15em;
    line-height: 1;
    border: none;
    background: none;
    padding: 0;
    margin-left: -1.6rem;
    width: 1.6rem;
    flex-shrink: 0;
    color: var(--fg-muted);
    cursor: pointer;
    opacity: 0;
  }
  .disclosure:hover { color: var(--fg); }
  .block:hover .disclosure, .disclosure[aria-expanded="false"] { opacity: 1; }
  .summary {
    font: inherit;
    border: none;
    background: none;
    padding: 0;
    color: var(--fg-muted);
    font-style: italic;
    cursor: pointer;
    text-align: left;
  }
  .summary:hover { color: var(--fg); }
  input {
    flex: 1;
    min-width: 0;
    font: inherit;
    font-weight: 600;
    color: var(--fg);
    background: none;
    border: none;
    outline: none;
    padding: 0;
  }
  .root input, .root .hashes { font-size: 1.25em; }
  input::placeholder { color: var(--fg-muted); font-weight: 400; font-style: italic; }
  .error { color: #c0392b; font-size: 0.85em; margin: 0 0 0.3rem; }
</style>
