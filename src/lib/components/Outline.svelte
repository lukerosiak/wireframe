<script lang="ts">
  import { EditorView } from "@codemirror/view";
  import { dropTarget, insertRefAfter } from "$lib/editor/references";
  import { autoScroller } from "$lib/autoscroll";
  import { filterTree, type DropZone, type TreeNode } from "$lib/tree";
  import OutlineItem from "./OutlineItem.svelte";

  let {
    tree,
    refsFrom,
    byId,
    selected,
    rightSelected,
    collapsed,
    onopen,
    ontoggle,
    oncollapseall,
    onexpandall,
    pinned,
    onpin,
    onhistory,
    onexport,
    onadd,
    onnew,
    onswitch,
    onrename,
    onhelp,
    onmove,
    onreference,
    ondelete,
    showRefs,
    onshowrefs,
  }: {
    tree: TreeNode[];
    refsFrom: Map<string, string[]>;
    byId: Map<string, TreeNode>;
    selected: string | null;
    rightSelected: string | null;
    /** Topics whose children are hidden; everything else is open. */
    collapsed: Set<string>;
    onopen: (id: string, e?: MouseEvent) => void;
    ontoggle: (id: string) => void;
    oncollapseall: () => void;
    onexpandall: () => void;
    /** Topics pinned to the bottom bar. */
    pinned: Set<string>;
    onpin: (id: string) => void;
    onhistory: (id: string) => void;
    onexport: (id: string) => void;
    onadd: (parent: string) => void;
    onnew: () => void;
    onswitch: () => void;
    /** Rename a document's file. */
    onrename: (id: string) => void;
    /** Show the keyboard shortcuts. */
    onhelp: () => void;
    onmove: (id: string, target: string, zone: DropZone) => void;
    /** Add a reference to `id` at the end of topic `target`. */
    onreference: (id: string, target: string) => void;
    ondelete: (id: string) => void;
    /** Show references under topics in the outline. */
    showRefs: boolean;
    onshowrefs: (show: boolean) => void;
  } = $props();

  const NO_REFS = new Map<string, string[]>();
  const shownRefs = $derived(showRefs ? refsFrom : NO_REFS);

  // ---- Filter box (bottom of the sidebar) --------------------------------
  let filter = $state("");
  const filtering = $derived(filter.trim() !== "");
  const shownTree = $derived(filterTree(tree, filter));
  /** While filtering, everything that matched is shown open. */
  const NONE_COLLAPSED = new Set<string>();
  const shownCollapsed = $derived(filtering ? NONE_COLLAPSED : collapsed);

  /** The first topic, in outline order, whose title matches the filter. */
  function firstMatch(): string | null {
    const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
    let found: string | null = null;
    const walk = (l: TreeNode[]) => {
      for (const n of l) {
        if (found) return;
        if (words.every((w) => n.title.toLowerCase().includes(w))) found = n.id;
        else walk(n.children);
      }
    };
    walk(shownTree);
    return found;
  }

  function filterKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      filter = "";
    } else if (e.key === "Enter") {
      // Open the first match (Shift: on the right), as in search.
      e.preventDefault();
      const id = firstMatch();
      if (id) onopen(id, new MouseEvent("click", { shiftKey: e.shiftKey }));
    }
  }

  // ---- Dragging ----------------------------------------------------------
  // Pointer events rather than HTML5 drag-and-drop: more predictable in the
  // webview, and leaves native file drops (images, documents) to Tauri.
  //
  //   drag within the outline           → move / reorder
  //   Option/Alt-drag onto a topic      → reference it from that topic
  //   drag into an editor               → reference it at that line
  //   drag onto a block's title         → reference it at the end of that topic

  type Target =
    | { kind: "outline"; id: string; zone: DropZone; ref: boolean }
    | { kind: "editor"; view: EditorView; line: import("@codemirror/state").Line }
    | { kind: "heading"; id: string };

  let pending: { id: string; x: number; y: number } | null = null;
  let dragging = $state<string | null>(null);
  let target = $state.raw<Target | null>(null);
  let marker = $state<{ left: number; top: number; width: number } | null>(null);
  let ghost = $state<{ x: number; y: number; title: string; ref: boolean } | null>(null);
  let justDragged = false;

  const drop = $derived(
    target?.kind === "outline" ? { id: target.id, zone: target.zone, ref: target.ref } : null,
  );

  function isWithin(id: string, ancestor: string): boolean {
    for (let n = byId.get(id); n; n = n.parent ? byId.get(n.parent) : undefined)
      if (n.id === ancestor) return true;
    return false;
  }

  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    const row = (e.target as HTMLElement).closest<HTMLElement>(".row[data-id]");
    if (!row || row.dataset.kind === "system" || (e.target as HTMLElement).closest(".disclosure, .add"))
      return;
    pending = { id: row.dataset.id!, x: e.clientX, y: e.clientY };
  }

  function locate(e: PointerEvent, id: string): Target | null {
    const el = document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null;
    if (!el) return null;

    // Over a pane.
    const block = el.closest<HTMLElement>("section.block[data-id]");
    if (block) {
      const blockId = block.dataset.id!;
      if (blockId === id || byId.get(blockId)?.kind === "system") return null; // no self-reference
      const heading = el.closest<HTMLElement>(".heading");
      if (heading) return { kind: "heading", id: blockId };
      const cm = el.closest<HTMLElement>(".cm-editor") ?? block.querySelector<HTMLElement>(".cm-editor");
      const view = cm && EditorView.findFromDOM(cm);
      if (!view) return null;
      return { kind: "editor", view, line: dropTarget(view, e.clientX, e.clientY).line };
    }

    // Over the outline.
    const row = el.closest<HTMLElement>(".row[data-id]");
    const t = row?.dataset.id;
    if (!row || !t) return null;
    if (e.altKey) {
      // Reference: always "inside" the target topic.
      if (t === id || row.dataset.kind === "system") return null;
      return { kind: "outline", id: t, zone: "inside", ref: true };
    }
    if (isWithin(t, id)) return null;
    const r = row.getBoundingClientRect();
    const f = (e.clientY - r.top) / r.height;
    const zone: DropZone =
      row.dataset.kind === "system"
        ? f < 0.5 ? "before" : "after"
        : f < 0.25 ? "before" : f > 0.75 ? "after" : "inside";
    return { kind: "outline", id: t, zone, ref: false };
  }

  /** The latest pointer position, to re-aim the drop after a scroll. */
  let lastMove: PointerEvent | null = null;
  const scroller = autoScroller(() => lastMove && aim(lastMove));

  function onpointermove(e: PointerEvent) {
    if (pending && !dragging) {
      if (Math.hypot(e.clientX - pending.x, e.clientY - pending.y) < 5) return;
      dragging = pending.id;
    }
    if (!dragging) return;
    lastMove = e;
    scroller.update(e.clientX, e.clientY);
    aim(e);
  }

  /** Work out the drop target under the pointer, and draw its marker. */
  function aim(e: PointerEvent) {
    if (!dragging) return;
    target = locate(e, dragging);
    const isRef = target?.kind === "editor" || target?.kind === "heading" || (target?.kind === "outline" && target.ref);
    ghost = { x: e.clientX, y: e.clientY, title: byId.get(dragging)?.title || "Untitled", ref: !!isRef };

    if (target?.kind === "editor") {
      marker = dropTarget(target.view, e.clientX, e.clientY).marker;
    } else if (target?.kind === "heading") {
      const h = (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement).closest(".heading")!;
      const r = h.getBoundingClientRect();
      marker = { left: r.left, width: r.width, top: r.bottom };
    } else {
      marker = null;
    }
  }

  function end(commit: boolean) {
    const id = dragging;
    const t = target;
    if (id) {
      justDragged = true;
      setTimeout(() => (justDragged = false), 0);
      if (commit && t) {
        if (t.kind === "editor") insertRefAfter(t.view, t.line, id);
        else if (t.kind === "heading") onreference(id, t.id);
        else if (t.ref) onreference(id, t.id);
        else onmove(id, t.id, t.zone);
      }
    }
    scroller.stop();
    lastMove = null;
    pending = null;
    dragging = null;
    target = null;
    marker = null;
    ghost = null;
  }

  function onclickcapture(e: MouseEvent) {
    // The click that ends a drag shouldn't also open the topic.
    if (justDragged) {
      e.stopPropagation();
      e.preventDefault();
    }
  }

  // ---- Context menu ------------------------------------------------------
  let menu = $state<{ id: string; x: number; y: number } | null>(null);

  function oncontextmenu(e: MouseEvent) {
    const row = (e.target as HTMLElement).closest<HTMLElement>(".row[data-id]");
    if (!row) return;
    e.preventDefault();
    menu = { id: row.dataset.id!, x: e.clientX, y: e.clientY };
  }

  function act(f: () => void) {
    f();
    menu = null;
  }
</script>

<svelte:window
  {onpointermove}
  onpointerup={() => end(true)}
  onkeydown={(e) => {
    if (e.key !== "Escape") return;
    if (dragging) end(false);
    menu = null;
  }}
  onblur={() => end(false)}
  onpointerdowncapture={(e) => {
    if (menu && !(e.target as HTMLElement).closest(".menu")) menu = null;
  }}
/>

<aside class="outline" class:is-dragging={dragging}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <ul class="tree" data-autoscroll {onpointerdown} {onclickcapture} {oncontextmenu}>
    {#each shownTree as node (node.id)}
      <OutlineItem
        {node}
        {selected}
        {rightSelected}
        collapsed={shownCollapsed}
        refsFrom={shownRefs}
        {byId}
        {drop}
        {dragging}
        {onopen}
        {ontoggle}
        {onadd}
      />
    {/each}
    {#if filtering && !shownTree.length}<li class="nomatch">No topics match</li>{/if}
  </ul>
  <div class="filter">
    <input
      bind:value={filter}
      onkeydown={filterKeydown}
      placeholder="Filter topics"
      spellcheck="false"
      aria-label="Filter the outline"
    />
    {#if filtering}
      <button class="clear" title="Clear (Escape)" aria-label="Clear filter" onclick={() => (filter = "")}>×</button>
    {/if}
  </div>
  <div class="actions">
    <div class="rowbuttons">
      <button class="muted" onclick={onexpandall}>Show all</button>
      <button class="muted" onclick={oncollapseall}>Collapse all</button>
    </div>
    <button onclick={onnew}>+ New topic</button>
    <label class="muted toggle-refs">
      <input type="checkbox" checked={showRefs} onchange={(e) => onshowrefs(e.currentTarget.checked)} />
      Show references
    </label>
    <div class="rowbuttons bottom">
      <button class="muted" onclick={onswitch}>Switch folder…</button>
      <button class="muted" onclick={onhelp} title="Keyboard shortcuts (⌘/Ctrl-T for the tutorial)">Help</button>
    </div>
  </div>
</aside>

{#if ghost}
  <div class="ghost" style:left="{ghost.x + 12}px" style:top="{ghost.y + 4}px">
    {#if ghost.ref}<span class="link">↗</span>{/if}{ghost.title}
  </div>
{/if}
{#if marker}
  <div class="marker" style:left="{marker.left}px" style:top="{marker.top}px" style:width="{marker.width}px"></div>
{/if}
{#if menu}
  {@const n = byId.get(menu.id)}
  <div class="menu" role="menu" style:left="{menu.x}px" style:top="{menu.y}px">
    <button role="menuitem" onclick={() => act(() => onopen(menu!.id))}>Open</button>
    <button role="menuitem" onclick={() => act(() => onopen(menu!.id, new MouseEvent("click", { shiftKey: true })))}
      >Open on the right</button
    >
    <button role="menuitem" onclick={() => act(() => onpin(menu!.id))}>
      {pinned.has(menu.id) ? "Unpin from the bar" : "Pin to the bar"}
    </button>
    {#if n?.kind === "document"}
      <button role="menuitem" onclick={() => act(() => onrename(menu!.id))}>Rename file…</button>
    {/if}
    {#if n?.kind !== "system"}
      <button role="menuitem" onclick={() => act(() => onhistory(menu!.id))}>History…</button>
      <button role="menuitem" onclick={() => act(() => onexport(menu!.id))}>Export…</button>
      <button role="menuitem" onclick={() => act(() => onadd(menu!.id))}>Add sub-topic</button>
      <hr />
      <button role="menuitem" class="danger" onclick={() => act(() => ondelete(menu!.id))}>Delete…</button>
    {/if}
  </div>
{/if}

<style>
  .outline {
    width: 17rem;
    /* Shrinks once the window is too narrow for 17rem plus a readable pane
       (titles ellipsize), rather than keeping its width and squeezing the
       text into what's left. */
    flex-shrink: 1;
    min-width: min(11rem, 30%);
    border-right: 1px solid var(--border);
    background: var(--bg-alt);
    display: flex;
    flex-direction: column;
    font-size: 0.9em;
    min-height: 0;
  }
  .is-dragging { cursor: grabbing; }
  .is-dragging :global(button) { cursor: grabbing; }
  .tree {
    list-style: none;
    margin: 0;
    padding: 0.5rem 0;
    flex: 1;
    overflow-y: auto;
  }
  .nomatch {
    padding: 0.3rem 0.9rem;
    color: var(--fg-muted);
    font-style: italic;
  }
  .filter {
    position: relative;
    padding: 0.5rem 0.75rem 0;
    border-top: 1px solid var(--border);
  }
  .filter input {
    width: 100%;
    font: inherit;
    font-size: 0.9em;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--border);
    padding: 0.25rem 1.6rem 0.25rem 0.45rem;
    outline: none;
    user-select: text;
  }
  .filter input:focus { border-color: var(--accent); }
  .filter .clear {
    position: absolute;
    right: 1rem;
    top: 0.62rem;
    border: none;
    padding: 0 0.2em;
    color: var(--fg-muted);
  }
  .filter .clear:hover { color: var(--fg); background: none; }
  .actions {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.6rem 0.75rem 0.75rem;
  }
  .actions button { text-align: left; font-size: 0.9em; }
  .rowbuttons {
    display: flex;
    gap: 1ch;
  }
  .rowbuttons button { flex: 1; }
  .rowbuttons button:last-child { text-align: right; }
  .bottom button:first-child { white-space: nowrap; }
  .bottom button:last-child { flex: 0 0 auto; text-align: center; }
  .muted { color: var(--fg-muted); }
  .muted:hover { color: var(--fg); }
  .toggle-refs {
    display: flex;
    align-items: center;
    gap: 0.5ch;
    font-size: 0.85em;
    cursor: pointer;
  }
  .toggle-refs input { margin: 0; accent-color: var(--accent); }
  .ghost {
    position: fixed;
    z-index: 100;
    pointer-events: none;
    padding: 0.15em 0.5em;
    max-width: 16rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.85em;
    background: var(--bg);
    border: 1px solid var(--accent);
  }
  .link { color: var(--accent); margin-right: 0.5ch; }
  .marker {
    position: fixed;
    z-index: 99;
    height: 2px;
    background: var(--accent);
    pointer-events: none;
  }
  .menu {
    position: fixed;
    z-index: 200;
    min-width: 11rem;
    display: flex;
    flex-direction: column;
    padding: 0.25rem 0;
    background: var(--bg);
    border: 1px solid var(--border);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.15);
    font-size: 0.85em;
  }
  .menu button {
    border: none;
    text-align: left;
    padding: 0.3rem 0.8rem;
  }
  .menu button:hover { background: var(--selection); }
  .menu hr {
    border: none;
    border-top: 1px solid var(--border);
    margin: 0.25rem 0;
    width: 100%;
  }
  .danger { color: #c0392b; }
</style>
