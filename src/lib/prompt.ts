// A small modal form that can be awaited from anywhere (an outline menu, a
// CodeMirror key binding): `await promptFields(…)` gives the values, or null
// if it was cancelled.

import { mount, unmount } from "svelte";
import PromptDialog from "$lib/components/PromptDialog.svelte";

export interface PromptField {
  key: string;
  label: string;
  value?: string;
  placeholder?: string;
  /** Checked on submit: a message keeps the dialog open and is shown. */
  validate?: (value: string) => string | null;
}

export interface PromptOptions {
  title: string;
  fields: PromptField[];
  submitLabel?: string;
  /** Runs on submit; a thrown error is shown in the dialog, which stays open. */
  onsubmit?: (values: Record<string, string>) => Promise<void> | void;
}

export function promptFields(opts: PromptOptions): Promise<Record<string, string> | null> {
  return new Promise((resolve) => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    let done = false;
    const finish = (v: Record<string, string> | null) => {
      if (done) return;
      done = true;
      resolve(v);
      unmount(instance);
      host.remove();
    };
    const instance = mount(PromptDialog, {
      target: host,
      props: { ...opts, ondone: finish, oncancel: () => finish(null) },
    });
  });
}
