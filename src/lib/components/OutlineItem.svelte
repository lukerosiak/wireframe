<script lang="ts">
  import type { DropZone, TreeNode } from "$lib/tree";
  import OutlineItem from "./OutlineItem.svelte";

  let {
    node,
    selected,
    rightSelected,
    collapsed,
    refsFrom,
    byId,
    drop,
    dragging,
    onopen,
    ontoggle,
    onadd,
  }: {
    node: TreeNode;
    selected: string | null;
    rightSelected: string | null;
    collapsed: Set<string>;
    refsFrom: Map<string, string[]>;
    byId: Map<string, TreeNode>;
    drop: { id: string; zone: DropZone; ref?: boolean } | null;
    dragging: string | null;
    onopen: (id: string, e: MouseEvent) => void;
    ontoggle: (id: string) => void;
    onadd: (parent: string) => void;
  } = $props();

  const open = $derived(!collapsed.has(node.id));
  const refs = $derived(refsFrom.get(node.id) ?? []);
  const hasChildren = $derived(node.children.length > 0 || refs.length > 0);
  const zone = $derived(drop?.id === node.id ? drop.zone : null);
</script>

<li>
  <div
    class="row"
    data-id={node.id}
    data-kind={node.kind}
    class:selected={selected === node.id}
    class:right-selected={rightSelected === node.id && selected !== node.id}
    class:system={node.kind === "system"}
    class:dragged={dragging === node.id}
    class:drop-before={zone === "before"}
    class:drop-after={zone === "after"}
    class:drop-inside={zone === "inside"}
    style:padding-left="{0.4 + node.depth * 1}rem"
    style:--indent="{1.5 + node.depth * 1}rem"
  >
    <button
      class="disclosure"
      class:hidden={!hasChildren}
      tabindex="-1"
      aria-label={open ? "Collapse" : "Expand"}
      onclick={() => ontoggle(node.id)}>{open ? "▾" : "▸"}</button>
    <button class="title" onclick={(e) => onopen(node.id, e)} title={node.title}>
      {#if node.title}{node.title}{:else}<span class="untitled">Untitled</span>{/if}
    </button>
    {#if node.kind !== "system"}
      <button class="add" tabindex="-1" title="Add sub-topic" onclick={() => onadd(node.id)}>+</button>
    {/if}
  </div>
  {#if open && hasChildren}
    <ul>
      {#each refs as r, i (i)}
        {@const target = byId.get(r)}
        <li>
          <div class="row refrow" style:padding-left="{0.4 + (node.depth + 1) * 1}rem">
            <span class="disclosure hidden"></span>
            <span class="link" aria-hidden="true">↗</span>
            {#if target}
              <button class="title" title="Reference — click: left · Shift-click: right" onclick={(e) => onopen(r, e)}
                >{target.title || "Untitled"}</button
              >
            {:else}
              <span class="title gone">deleted topic</span>
            {/if}
          </div>
        </li>
      {/each}
      {#each node.children as child (child.id)}
        <OutlineItem
          node={child}
          {selected}
          {rightSelected}
          {collapsed}
          {refsFrom}
          {byId}
          {drop}
          {dragging}
          {onopen}
          {ontoggle}
          {onadd}
        />
      {/each}
    </ul>
  {/if}
</li>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: flex;
    align-items: center;
    padding-right: 0.3rem;
    position: relative;
  }
  .row:hover { background: color-mix(in srgb, var(--fg) 6%, transparent); }
  .row.selected { background: var(--selection); }
  .row.right-selected { box-shadow: inset 2px 0 0 var(--accent); }
  .row.dragged { opacity: 0.4; }
  .row.drop-inside { outline: 1px solid var(--accent); outline-offset: -1px; }
  .row.drop-before::before,
  .row.drop-after::after {
    content: "";
    position: absolute;
    left: var(--indent, 0);
    right: 0;
    height: 2px;
    background: var(--accent);
    pointer-events: none;
  }
  .row.drop-before::before { top: -1px; }
  .row.drop-after::after { bottom: -1px; }
  button {
    border: none;
    padding: 0.2em 0;
    background: none;
  }
  .disclosure {
    width: 1.1rem;
    flex-shrink: 0;
    color: var(--fg-muted);
    font-size: 0.75em;
    text-align: center;
  }
  .disclosure.hidden { visibility: hidden; }
  .title {
    flex: 1;
    min-width: 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .system .title { color: var(--fg-muted); }
  .untitled { color: var(--fg-muted); font-style: italic; }
  .refrow .title { color: var(--fg-muted); font-style: italic; }
  .refrow .title:hover { color: var(--accent); }
  .link {
    color: var(--accent);
    margin-right: 0.5ch;
    font-size: 0.9em;
  }
  .gone { text-decoration: line-through; padding: 0.2em 0; }
  .add {
    visibility: hidden;
    color: var(--fg-muted);
    width: 1.2rem;
  }
  .row:hover .add { visibility: visible; }
  .add:hover { color: var(--accent); }
</style>
