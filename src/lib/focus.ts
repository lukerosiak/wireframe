// Moving the cursor between blocks, including to blocks that haven't
// rendered yet (e.g. a topic just created by a split): the request waits
// until that block registers.

export type FocusTarget =
  | { part: "title"; at: "start" | "end" }
  | { part: "body"; at: "start" | "end" | number };

export interface BlockApi {
  focus(t: FocusTarget): void;
}

/** A topic can be on screen twice (both panes), so blocks are keyed by pane too. */
export type PaneId = "left" | "right";
const key = (pane: PaneId, id: string) => `${pane}:${id}`;

const blocks = new Map<string, BlockApi>();
let pending: { key: string; target: FocusTarget } | null = null;

export function focusBlock(pane: PaneId, id: string, target: FocusTarget) {
  const api = blocks.get(key(pane, id));
  if (api) {
    pending = null;
    api.focus(target);
  } else {
    pending = { key: key(pane, id), target };
  }
}

export function registerBlock(pane: PaneId, id: string, api: BlockApi) {
  const k = key(pane, id);
  blocks.set(k, api);
  if (pending?.key === k) {
    const t = pending.target;
    pending = null;
    // Let the editor finish mounting first.
    setTimeout(() => api.focus(t), 0);
  }
  return () => {
    if (blocks.get(k) === api) blocks.delete(k);
  };
}
