// Imperative entry point for the image title/source prompt, so the paste and
// drop handlers (deep inside a CodeMirror extension) can just `await` it.

import { mount, unmount } from "svelte";
import ImagePromptDialog from "$lib/components/ImagePromptDialog.svelte";

export function promptForImage(): Promise<{ title: string; source: string } | null> {
  return new Promise((resolve) => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    let done = false;
    const finish = (v: { title: string; source: string } | null) => {
      if (done) return;
      done = true;
      resolve(v);
      unmount(instance);
      host.remove();
    };
    const instance = mount(ImagePromptDialog, {
      target: host,
      props: { onsubmit: finish, oncancel: () => finish(null) },
    });
  });
}
