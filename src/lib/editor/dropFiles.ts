// File drops are left to Tauri (see CLAUDE.md), not HTML5 drag-and-drop: a
// dropped image is placed in whichever editor it physically landed in, or
// the nearest one in that pane, after the line under the pointer.
//
// Units: Tauri types the drop position as a PhysicalPosition. On macOS
// (WKWebView's draggingLocation, in points) and Linux (GTK widget
// coordinates) it is really in CSS pixels already: dividing by
// devicePixelRatio halved it on a Retina screen, so drops landed nowhere.
// On Windows it is physical (WebView2 reports client pixels via
// ScreenToClient), so there it does need dividing on a scaled display.

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { EditorView } from "@codemirror/view";
import { dropTarget } from "./references";
import { insertDroppedImage } from "./paste";
import { isWindows } from "$lib/api";

const IMAGE_EXTS = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"]);

function isImagePath(path: string) {
  const ext = path.split(".").pop()?.toLowerCase();
  return !!ext && IMAGE_EXTS.has(ext);
}

/**
 * The editable editor at (x, y), or else the nearest one (by vertical
 * distance) in the pane under the point — so a drop between blocks or on a
 * title still lands somewhere sensible.
 */
function viewNear(x: number, y: number): { view: EditorView; y: number } | null {
  const el = document.elementFromPoint(x, y) as HTMLElement | null;
  const scope = el?.closest<HTMLElement>(".frame");
  if (!scope) return null;
  let best: { view: EditorView; y: number } | null = null;
  let bestDist = Infinity;
  for (const dom of scope.querySelectorAll<HTMLElement>(".cm-editor")) {
    const view = EditorView.findFromDOM(dom);
    if (!view || view.state.readOnly) continue;
    const r = dom.getBoundingClientRect();
    const dist = y < r.top ? r.top - y : y > r.bottom ? y - r.bottom : 0;
    if (dist < bestDist) {
      bestDist = dist;
      best = { view, y: Math.min(Math.max(y, r.top + 1), r.bottom - 1) };
    }
  }
  return best;
}

let marker: HTMLDivElement | null = null;

function showMarker(m: { left: number; top: number; width: number } | null) {
  if (!m) {
    marker?.remove();
    marker = null;
    return;
  }
  if (!marker) {
    marker = document.createElement("div");
    marker.className = "drop-marker";
    document.body.appendChild(marker);
  }
  Object.assign(marker.style, { left: `${m.left}px`, top: `${m.top}px`, width: `${m.width}px` });
}

/** Call once (e.g. from the Shell) to start handling file drops app-wide. */
export function initDropHandling() {
  let images = false;
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "leave") {
      images = false;
      return showMarker(null);
    }
    if (p.type === "enter") images = p.paths.some(isImagePath);
    if (!images) return;
    const scale = isWindows ? window.devicePixelRatio || 1 : 1;
    const x = p.position.x / scale;
    const y = p.position.y / scale;
    const hit = viewNear(x, y);
    if (p.type !== "drop") {
      showMarker(hit ? dropTarget(hit.view, x, hit.y).marker : null);
      return;
    }
    showMarker(null);
    images = false;
    if (!hit) return;
    const pos = dropTarget(hit.view, x, hit.y).line.from;
    const paths = p.paths.filter(isImagePath);
    (async () => {
      for (const path of paths) await insertDroppedImage(hit.view, pos, path);
    })();
  });
}
