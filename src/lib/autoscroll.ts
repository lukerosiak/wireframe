// Scrolling while dragging: when the pointer comes near the top or bottom of
// a scrollable area marked `data-autoscroll` (the outline, a pane), scroll it,
// faster the closer the pointer gets. Pointer-event drags (see CLAUDE.md) get
// none of the browser's built-in drag scrolling, so this supplies it.

const EDGE = 48; // px from the edge where scrolling starts
const MAX = 20; // px per frame at the very edge

export function autoScroller(onscroll: () => void) {
  let el: HTMLElement | null = null;
  let speed = 0;
  let frame = 0;

  function tick() {
    if (!el || !speed) {
      frame = 0;
      return;
    }
    const before = el.scrollTop;
    el.scrollTop += speed;
    // What's under the pointer changed: let the drag re-aim.
    if (el.scrollTop !== before) onscroll();
    frame = requestAnimationFrame(tick);
  }

  return {
    /** Call on every pointer move during the drag. */
    update(x: number, y: number) {
      const under = (document.elementFromPoint(x, y) as HTMLElement | null)?.closest<HTMLElement>("[data-autoscroll]");
      if (under) el = under;
      else if (el) {
        // Dragged past the area's edge (onto a header or footer): keep
        // scrolling it as long as the pointer is still in its column.
        const r = el.getBoundingClientRect();
        if (x < r.left || x > r.right) el = null;
      }
      speed = 0;
      if (el) {
        const r = el.getBoundingClientRect();
        if (y < r.top + EDGE) speed = -MAX * Math.min(1, (r.top + EDGE - y) / EDGE);
        else if (y > r.bottom - EDGE) speed = MAX * Math.min(1, (y - (r.bottom - EDGE)) / EDGE);
      }
      if (speed && !frame) frame = requestAnimationFrame(tick);
    },
    stop() {
      speed = 0;
      el = null;
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
    },
  };
}
