<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    createTopic,
    extractDocs,
    isMac,
    local,
    deleteTopic,
    moveTopic,
    listConflicts,
    onDocsChanged,
    onTopicsChanged,
    rescan,
    renameDocument,
    scanDocs,
    type VaultInfo,
  } from "$lib/api";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { EditorView } from "@codemirror/view";
  import { appendRef } from "$lib/editor/references";
  import { initDropHandling } from "$lib/editor/dropFiles";
  import { matchOffset } from "$lib/search";
  import { ensureLoaded, flushAll, getDoc, onSaved } from "$lib/docs.svelte";
  import { focusBlock, type PaneId } from "$lib/focus";
  import { nav, tree } from "$lib/outline.svelte";
  import { ancestors, short, type DropZone } from "$lib/tree";
  import { promptFields } from "$lib/prompt";
  import Outline from "./Outline.svelte";
  import Help from "./Help.svelte";
  import Search from "./Search.svelte";
  import History from "./History.svelte";
  import Conflicts from "./Conflicts.svelte";
  import Export from "./Export.svelte";
  import PaneFrame from "./PaneFrame.svelte";
  import RecentTabs from "./RecentTabs.svelte";
  import PinnedTabs from "./PinnedTabs.svelte";

  let { vault, onclose }: { vault: VaultInfo; onclose: () => void } = $props();

  // Per-vault UI state remembered between launches. The page remounts Shell
  // when the vault changes, so reading the initial `vault` is intended.
  const v = untrack(() => vault);
  const store = {
    sidebar: local(v, "sidebar", true),
    open: local<string | null>(v, "open", null),
    right: local<string | null>(v, "right", null),
    recent: local<string[]>(v, "recent", []),
    split: local<number>(v, "split", 0.5),
    // Collapsed rather than expanded, so the outline starts fully open and a
    // topic arriving from another machine shows up rather than hiding.
    collapsed: local<string[]>(v, "collapsed", []),
    showRefs: local<boolean>(v, "showRefs", false),
    // Topics kept on the bottom bar on purpose, unlike the recent tabs.
    pinned: local<string[]>(v, "pinned", []),
  };
  const MAX_RECENT = 5;
  /** The data folder's name: `wireframe`, or `treemap` in a vault from before the rename. */
  const dataFolder = v.dir.split(/[\\/]/).filter(Boolean).pop() ?? "wireframe";

  const nodes = $derived(tree.nodes);
  const byId = $derived(tree.byId);
  let sidebarOpen = $state(store.sidebar.get());
  /** Topic shown in the left pane. */
  let openId = $state<string | null>(store.open.get());
  /** Topic shown in the right pane (null = single pane). */
  let rightId = $state<string | null>(store.right.get());
  /** Last topics opened in the right pane, newest first. */
  let recent = $state<string[]>(store.recent.get());
  /** Left pane's share of the width when split. */
  let split = $state(store.split.get());
  let collapsed = $state(new Set(store.collapsed.get()));
  let showRefs = $state(store.showRefs.get());
  /** Topics pinned to the bottom bar, in the order they were pinned. */
  let pinned = $state<string[]>(store.pinned.get());
  const pinnedSet = $derived(new Set(pinned));
  /** The search overlay (Cmd/Ctrl-G, or `/` outside a text field). */
  let searchOpen = $state(false);
  /** The keyboard shortcuts list. */
  let helpOpen = $state(false);
  /** Topic whose revisions are open, if any. */
  let historyFor = $state<string | null>(null);
  /** Topic being exported, if any. */
  let exportFor = $state<string | null>(null);
  /** Syncthing conflict copies waiting to be resolved. */
  let conflicts = $state(0);
  let conflictsOpen = $state(false);

  async function checkConflicts() {
    try {
      conflicts = (await listConflicts()).length;
    } catch (e) {
      console.warn("wireframe: conflicts", e);
    }
  }
  $effect(() => store.showRefs.set(showRefs));
  $effect(() => store.pinned.set(pinned));

  function togglePin(id: string) {
    pinned = pinned.includes(id) ? pinned.filter((p) => p !== id) : [...pinned, id];
  }

  $effect(() => store.sidebar.set(sidebarOpen));
  $effect(() => store.open.set(openId));
  $effect(() => store.right.set(rightId));
  $effect(() => store.recent.set(recent));
  $effect(() => store.split.set(split));
  $effect(() => store.collapsed.set([...collapsed]));

  async function refresh() {
    await tree.refresh();
    const exists = (id: string | null) => !!id && nodes.some((n) => n.id === id);
    if (!exists(openId)) openId = null;
    if (!exists(rightId)) rightId = null;
    recent = recent.filter(exists);
  }

  function reveal(id: string) {
    // Reveal it in the outline: nothing on the way down stays collapsed.
    const next = new Set(collapsed);
    for (const a of ancestors(nodes, id)) next.delete(a);
    collapsed = next;
  }

  /** Reveal `id` and open it, so something just added under it is visible. */
  function expand(id: string) {
    const next = new Set(collapsed);
    for (const a of [id, ...ancestors(nodes, id)]) next.delete(a);
    collapsed = next;
  }

  function open(id: string) {
    openId = id;
    reveal(id);
  }

  function openRight(id: string) {
    rightId = id;
    recent = [id, ...recent.filter((r) => r !== id)].slice(0, MAX_RECENT);
    reveal(id);
  }

  /** Plain click → left pane; Shift-click → right pane. */
  function openFrom(id: string, e?: MouseEvent) {
    if (e?.shiftKey) openRight(id);
    else open(id);
  }

  /** Is `id` shown as a block in the pane rooted at `root`? */
  function shows(root: string | null, id: string) {
    return !!root && (id === root || ancestors(nodes, id).includes(root));
  }

  function toggle(id: string) {
    const next = new Set(collapsed);
    if (!next.delete(id)) next.add(id);
    collapsed = next;
  }

  /** Collapse every topic that has something under it; Show all re-opens. */
  function collapseAll() {
    const refs = tree.refsFrom;
    collapsed = new Set(nodes.filter((n) => nodes.some((m) => m.parent === n.id) || refs.has(n.id)).map((n) => n.id));
  }

  async function add(parent: string | null) {
    const siblings = nodes.filter((n) => n.parent === parent && n.kind !== "system");
    const after = siblings.length ? siblings[siblings.length - 1].id : null;
    const t = await createTopic(parent, after);
    await refresh();
    // Already visible as a block in a pane? Then just move the cursor there.
    let pane: PaneId = "left";
    if (parent && shows(openId, parent)) reveal(t.id);
    else if (parent && shows(rightId, parent)) (pane = "right"), reveal(t.id);
    else open(t.id);
    focusBlock(pane, t.id, { part: "title", at: "end" });
  }

  let notice = $state("");
  function flash(msg: string) {
    notice = msg;
    setTimeout(() => (notice = ""), 5000);
  }

  /** Rename a document's file from the outline. Its topic and references follow. */
  async function renameDoc(id: string) {
    const n = byId.get(id);
    if (!n || n.kind !== "document") return;
    const done = await promptFields({
      title: "Rename file",
      fields: [
        {
          key: "name",
          label: "File name (the extension is kept)",
          value: n.title,
          validate: (v) => (v ? null : "Enter a name."),
        },
      ],
      submitLabel: "Rename",
      onsubmit: (v) => renameDocument(id, v.name),
    });
    if (done) await refresh();
  }

  /** Option-drag in the outline: reference `id` from inside `targetId`. */
  async function addReference(id: string, targetId: string) {
    if (id === targetId) return;
    await ensureLoaded([targetId]);
    const doc = getDoc(targetId);
    doc.edit({ body: appendRef(doc.body, id) });
    await doc.flush();
    expand(targetId);
  }

  async function remove(id: string) {
    const n = byId.get(id);
    if (!n || n.kind === "system") return;
    try {
      const ids = tree.subtree(id);
      const refs = tree.backlinks(ids);
      const subs = ids.length - 1;
      const what = `“${short(n.title)}”${subs ? ` and its ${subs} sub-topic${subs > 1 ? "s" : ""}` : ""}`;
      const where = refs.length
        ? `\n\nIt is referenced from:\n${refs.slice(0, 8).map((r) => `• ${short(r.title)}`).join("\n")}${refs.length > 8 ? `\n…and ${refs.length - 8} more` : ""}\n\nThose references will show as “deleted topic”.`
        : "";
      const ok = await ask(`Delete ${what}?${where}\n\nA copy is kept in ${dataFolder}/history/.`, {
        title: "Delete topic",
        kind: "warning",
        okLabel: "Delete",
        cancelLabel: "Cancel",
      });
      if (!ok) return;
      for (const i of ids) getDoc(i).discard();
      await deleteTopic(id);
    } catch (e) {
      flash(`Couldn't delete: ${e}`);
    }
    await refresh();
  }

  /** Drop `id` before/after/inside `targetId` in the outline. */
  async function move(id: string, targetId: string, zone: DropZone) {
    const target = nodes.find((n) => n.id === targetId);
    if (!target || id === targetId) return;
    const kids = (p: string | null) => nodes.filter((n) => n.parent === p && n.id !== id);
    let parent: string | null, after: string | null;
    if (zone === "inside") {
      parent = target.id;
      const c = kids(parent);
      after = c.length ? c[c.length - 1].id : null;
    } else {
      // Topics shown at top level because their parent is missing are
      // treated as top-level for placement.
      parent = target.parent && nodes.some((n) => n.id === target.parent) ? target.parent : null;
      const sibs = parent ? kids(parent) : nodes.filter((n) => !n.parent || !nodes.some((m) => m.id === n.parent)).filter((n) => n.id !== id);
      const i = sibs.findIndex((n) => n.id === target.id);
      after = zone === "after" ? target.id : i > 0 ? sibs[i - 1].id : null;
    }
    try {
      await moveTopic(id, parent, after);
      if (zone === "inside") expand(target.id);
    } catch (e) {
      flash(String(e));
    }
    await refresh();
  }

  // ---- Resizable split ------------------------------------------------
  let panesEl = $state<HTMLElement>();
  function startResize(e: PointerEvent) {
    e.preventDefault();
    const box = panesEl!.getBoundingClientRect();
    const onmove = (ev: PointerEvent) => {
      split = Math.min(0.8, Math.max(0.2, (ev.clientX - box.left) / box.width));
    };
    const onup = () => {
      window.removeEventListener("pointermove", onmove);
      window.removeEventListener("pointerup", onup);
    };
    window.addEventListener("pointermove", onmove);
    window.addEventListener("pointerup", onup);
  }

  let leftFrame = $state<PaneFrame>();
  let rightFrame = $state<PaneFrame>();

  function openFind(from: HTMLElement | null) {
    const inRight = from?.closest?.<HTMLElement>(".frame")?.dataset.pane === "right";
    const frame = inRight && rightFrame ? rightFrame : (leftFrame ?? rightFrame);
    // Start from a short selection in the editor, as browsers do.
    let text = "";
    const cm = from?.closest?.<HTMLElement>(".cm-editor");
    const view = cm ? EditorView.findFromDOM(cm) : null;
    if (view) {
      const { from: a, to: b } = view.state.selection.main;
      const sel = view.state.sliceDoc(a, b);
      if (sel && sel.length <= 200 && !sel.includes("\n")) text = sel;
    }
    frame?.openFind(text);
  }

  function onKeydown(e: KeyboardEvent) {
    // Shift-→ toggles the outline when focus isn't in a text field (inside the
    // editor it must keep extending the selection). Cmd/Ctrl-\ works anywhere.
    const inText = (e.target as HTMLElement)?.closest?.(".cm-editor, input, textarea");
    const modShortcut = (isMac ? e.metaKey : e.ctrlKey) && e.key === "\\";
    const shiftRight =
      e.shiftKey && e.key === "ArrowRight" && !e.metaKey && !e.ctrlKey && !e.altKey && !inText;
    if (modShortcut || shiftRight) {
      e.preventDefault();
      sidebarOpen = !sidebarOpen;
    }
    if ((isMac ? e.metaKey : e.ctrlKey) && e.key === "s") {
      e.preventDefault();
      flushAll();
    }
    // Find in the pane that has focus (the left one otherwise). Ctrl-F on a
    // Mac too, as asked for, over Emacs-style "cursor right".
    if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f" && (isMac || e.ctrlKey)) {
      e.preventDefault();
      openFind(e.target as HTMLElement);
      return;
    }
    // Cmd/Ctrl-G anywhere (Ctrl-G on a Mac too); `/` only when it isn't being
    // typed into something. Cmd/Ctrl-K is the editor's "add link".
    const searchKey = (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "g" && (isMac || e.ctrlKey);
    if (searchKey || (e.key === "/" && !inText)) {
      e.preventDefault();
      searchOpen = true;
    }
  }

  /**
   * Open a search result, and put the cursor on the match so a long topic
   * doesn't open at the top with the match somewhere below the fold.
   */
  async function openHit(id: string, right: boolean, query: string) {
    searchOpen = false;
    if (right) openRight(id);
    else open(id);
    await ensureLoaded([id]);
    const at = matchOffset(getDoc(id).body, query);
    focusBlock(right ? "right" : "left", id, at === null ? { part: "title", at: "end" } : { part: "body", at });
  }

  /**
   * Extract the text of any document that doesn't have it yet. The backend
   * scans `docs/` when the vault opens; pulling the text out can be slow
   * (OCR), so it runs after the outline is already on screen.
   */
  async function catchUpDocs() {
    try {
      const pending = await scanDocs();
      if (pending.length) {
        await extractDocs(pending);
        await refresh();
      }
    } catch (e) {
      console.warn("wireframe: documents", e);
    }
  }

  onMount(() => {
    refresh().then(catchUpDocs).then(checkConflicts);
    const unlisten = onTopicsChanged(() => {
      refresh();
      checkConflicts();
    });
    const unDocs = onDocsChanged(refresh);
    const offSaved = onSaved(refresh);
    const unDrop = initDropHandling();
    nav.open = openFrom;
    nav.openRight = openRight;
    // Watcher events can be missed while the window is out of focus or the
    // machine is asleep, so take a full look whenever it comes back.
    const onFocus = () => {
      rescan().catch((e) => console.warn("wireframe: rescan", e));
      checkConflicts();
    };
    window.addEventListener("focus", onFocus);
    return () => {
      unlisten.then((f) => f());
      unDocs.then((f) => f());
      unDrop.then((f) => f());
      window.removeEventListener("focus", onFocus);
      offSaved();
      flushAll();
    };
  });
</script>

<svelte:window onkeydown={onKeydown} onblur={flushAll} />

<div class="shell" class:mac={isMac}>
  <header data-tauri-drag-region>
    <button
      class="toggle"
      class:on={sidebarOpen}
      title="Outline (Shift-→ or {isMac ? '⌘' : 'Ctrl-'}\)"
      aria-label="Toggle outline"
      aria-pressed={sidebarOpen}
      onclick={() => (sidebarOpen = !sidebarOpen)}>☰</button>
    <span class="vault" data-tauri-drag-region>{vault.name}</span>
  </header>

  <div class="body">
    {#if sidebarOpen}
      <Outline
        tree={tree.tree}
        refsFrom={tree.refsFrom}
        {byId}
        rightSelected={rightId}
        selected={openId}
        {collapsed}
        onopen={openFrom}
        ontoggle={toggle}
        oncollapseall={collapseAll}
        onexpandall={() => (collapsed = new Set())}
        pinned={pinnedSet}
        onpin={togglePin}
        onhistory={(id) => (historyFor = id)}
        onexport={(id) => (exportFor = id)}
        onadd={(parent) => add(parent)}
        onnew={() => add(null)}
        onswitch={onclose}
        onrename={renameDoc}
        onhelp={() => (helpOpen = true)}
        onmove={move}
        onreference={addReference}
        {showRefs}
        onshowrefs={(v) => (showRefs = v)}
        ondelete={remove}
      />
    {/if}
    <main class="panes" bind:this={panesEl}>
      <div class="pane" style:flex-basis={rightId ? `${split * 100}%` : "100%"}>
        {#if openId}
          <PaneFrame bind:this={leftFrame} pane="left" rootId={openId} {byId} onopen={open} onstructure={refresh} />
        {:else}
          <p class="empty">Open a topic from the outline, or create one with <b>+ New topic</b>.<br />
            Shift-click a topic to open it on the right.</p>
        {/if}
      </div>
      {#if rightId}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="divider" onpointerdown={startResize}></div>
        <div class="pane" style:flex-basis="{(1 - split) * 100}%">
          <PaneFrame
            bind:this={rightFrame}
            pane="right"
            rootId={rightId}
            {byId}
            onopen={openRight}
            onclose={() => (rightId = null)}
            onstructure={refresh}
          />
        </div>
      {/if}
    </main>
  </div>

  <footer class="tabs">
    {#if conflicts}
      <button class="conflicts" onclick={() => (conflictsOpen = true)}>
        {conflicts} sync conflict{conflicts > 1 ? "s" : ""}…
      </button>
    {/if}
    {#if notice}<span class="error">{notice}</span>
    {:else}
      <PinnedTabs ids={pinned} {byId} active={openId} onopen={openFrom} onunpin={togglePin} />
      <RecentTabs ids={recent} {byId} active={rightId} onopen={openFrom} />
    {/if}
  </footer>
</div>

{#if searchOpen}
  <Search current={openId} onopen={openHit} onclose={() => (searchOpen = false)} />
{/if}

{#if helpOpen}
  <Help onclose={() => (helpOpen = false)} />
{/if}

{#if historyFor}
  <History id={historyFor} onclose={() => (historyFor = null)} onrestored={refresh} />
{/if}

{#if exportFor}
  <Export id={exportFor} onclose={() => (exportFor = null)} />
{/if}

{#if conflictsOpen}
  <Conflicts
    onclose={() => (conflictsOpen = false)}
    onresolved={() => {
      refresh();
      checkConflicts();
    }}
  />
{/if}

<style>
  .shell {
    height: 100vh;
    display: grid;
    /* minmax(0, …), not 1fr: an auto column is at least as wide as its
       content's min-content width, so shrinking the window past that pushed
       the panes off the right edge, where `overflow: hidden` on the body cut
       them off with nothing to scroll. */
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto 1fr auto;
  }

  header {
    height: 36px;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0 0.75rem;
    border-bottom: 1px solid var(--border);
  }
  /* Leave room for the macOS traffic lights (overlay title bar). */
  .mac header { padding-left: 78px; }

  .toggle {
    border: none;
    padding: 0.1em 0.45em;
    color: var(--fg-muted);
  }
  .toggle.on { color: var(--accent); }
  .vault {
    color: var(--fg-muted);
    font-size: 0.85em;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .body {
    display: flex;
    min-width: 0;
    min-height: 0;
  }
  .panes {
    flex: 1;
    /* The pane keeps a readable width and the outline gives way first (it can
       shrink to min-width). Capped as a percentage so the two floors can
       never add up to more than the window. */
    min-width: min(20rem, 55%);
    display: flex;
  }
  .pane {
    flex-grow: 0;
    flex-shrink: 1;
    min-width: 0;
  }
  .divider {
    width: 5px;
    margin: 0 -2px;
    flex-shrink: 0;
    cursor: col-resize;
    position: relative;
    z-index: 1;
  }
  .divider::after {
    content: "";
    position: absolute;
    inset: 0 2px;
    background: var(--border);
  }
  .divider:hover::after { background: var(--accent); }
  .empty {
    color: var(--fg-muted);
    text-align: center;
    margin-top: 30vh;
    padding: 0 1rem;
  }

  .tabs {
    height: 28px;
    display: flex;
    align-items: stretch;
    padding: 0 0.5rem;
    border-top: 1px solid var(--border);
    font-size: 0.8em;
  }
  .error { color: #c0392b; }
  .conflicts {
    align-self: center;
    font: inherit;
    border: 1px solid var(--accent);
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    color: var(--fg);
    padding: 0 0.6rem;
    margin-right: 0.8ch;
    cursor: pointer;
    white-space: nowrap;
  }
</style>
