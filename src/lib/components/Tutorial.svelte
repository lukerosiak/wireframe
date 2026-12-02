<script lang="ts">
  // The tutorial: what Wireframe is for and how to use it, with screenshots
  // (static/tutorial/, taken from the real UI by scripts/tutorial/shoot.mjs).
  // Opens on first launch, before any folder has been chosen, and with
  // ⌘/Ctrl-T at any time.
  import { onMount } from "svelte";
  import { isMac } from "$lib/api";

  let { onclose, onstart }: { onclose: () => void; onstart?: () => void } = $props();

  const mod = isMac ? "⌘" : "Ctrl-";
  const alt = isMac ? "⌥" : "Alt-";
  let closeButton = $state<HTMLButtonElement>();
  onMount(() => closeButton?.focus());
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    }
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="sheet" role="dialog" aria-modal="true" aria-label="Wireframe tutorial" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <header>
      <span class="name">wireframe</span>
      <span class="sub">Tutorial</span>
      <span class="hint">{mod}T opens this again</span>
      <button bind:this={closeButton} class="close" aria-label="Close tutorial" onclick={onclose}>×</button>
    </header>

    <article>
      <h1>Notes for an investigation that sprawls</h1>
      <p class="lead">
        Wireframe keeps the notes for a big, tangled story: the people, companies, places and events, how they
        connect, and the documents and pictures that back it all up. You write in plain Markdown, arrange it as a
        tree of <b>topics</b>, and link any topic to any other.
      </p>
      {#if onstart}
        <p><button class="primary" onclick={onstart}>Choose a folder to start…</button></p>
      {/if}

      <figure>
        <img src="/tutorial/overview.png" alt="The Wireframe window: an outline of topics on the left, a topic and its sub-topics on the right" />
        <figcaption>The outline of topics on the left; the open topic, with everything under it, on the right.</figcaption>
      </figure>

      <h2>Your folder</h2>
      <p>
        When you start, you choose a folder. Wireframe keeps everything in a <code>wireframe</code> folder inside
        it, as ordinary files: one Markdown file per topic, plus <code>docs</code> for your source documents and
        <code>images</code> for pictures. Nothing is locked inside the app, and the folder can be synced between
        computers with Syncthing.
      </p>

      <h2>Topics and sub-topics</h2>
      <p>
        Everything is a topic: a title and some text. Topics nest, so a case can have <i>People</i> and
        <i>Companies</i> under it, and each person their own topic under that. Opening a topic shows it and all its
        sub-topics as one continuous page you can scroll and edit.
      </p>
      <ul>
        <li>Type <kbd>#</kbd> and a space at the start of a line to <b>split</b> the topic there: the rest of the line becomes a new topic's title and what follows becomes its text. <kbd>##</kbd> makes a sub-topic, <kbd>###</kbd> a sub-sub-topic.</li>
        <li>Press <kbd>Backspace</kbd> at the start of a title to <b>merge</b> that topic back into the one above.</li>
        <li>Pressing <kbd>Enter</kbd> in the middle of a title ends the title there and moves the rest into the text, handy after pasting a long headline.</li>
        <li>Click the ▾ beside a title to collapse a long topic to one line.</li>
      </ul>

      <h2>The outline</h2>
      <p>
        The outline (toggle it with <kbd>{mod}\</kbd>, or <kbd>Shift</kbd>-<kbd>→</kbd> when you're not typing) lists
        every topic. Click one to open it. Drag one to move it or put it in a different order. Right-click for more:
        pin it to the bottom bar, see its history, export it, add a sub-topic or delete it.
      </p>
      <figure class="narrow">
        <img src="/tutorial/filter.png" alt="The outline filtered to topics matching “pell”" />
        <figcaption>Type in the box at the bottom to filter the outline. Enter opens the first match.</figcaption>
      </figure>

      <h2>Two panes</h2>
      <p>
        <kbd>Shift</kbd>-click a topic to open it on the right, beside the one you're working on. The bottom bar
        keeps the last few topics opened that way, after any you've pinned, so you can flip between them. The same
        topic can be open in both panes; an edit in one shows up in the other as you type.
      </p>
      <figure>
        <img src="/tutorial/panes.png" alt="Two panes: Dana Whitfield on the left, Bramble Logistics on the right" />
        <figcaption>A person on the left, a company on the right, and recent topics along the bottom.</figcaption>
      </figure>

      <h2>References: linking topics</h2>
      <p>
        A topic often belongs in one place but matters in another. Drag it from the outline into a page and a
        <b>reference</b> appears where you drop it: a link to the topic, not a copy. Click it to open the topic on
        the right (<kbd>{mod}</kbd>-click: on the left), or press ▸ to read it in place.
      </p>
      <p>
        Every topic lists, under its text, the topics that refer to it, marked ↙. Drag a reference by its ⠿ grip
        to move it, or <kbd>{alt}</kbd>-drag in the outline to add one without leaving the outline.
      </p>
      <figure>
        <img src="/tutorial/references.png" alt="A topic with two references, one opened to show its text" />
        <figcaption>References to two other topics, one opened to read in place.</figcaption>
      </figure>

      <h2>Documents</h2>
      <p>
        Put PDFs, Word files and text files in the <code>docs</code> folder (sub-folders are fine). They appear under
        <b>Documents</b> in the outline, and their text is pulled out so search can find what's in them. Scanned
        PDFs under 20 pages are read with OCR. Drag a document into a page to cite it there; click its name to open
        the file, or ▸ to see the text.
      </p>
      <figure>
        <img src="/tutorial/documents.png" alt="A document card opened to show its extracted text" />
        <figcaption>A filing, cited in a topic, with its text.</figcaption>
      </figure>
      <p>Right-click a document in the outline to rename its file. Everything that cites it keeps working.</p>

      <h2>Images</h2>
      <p>
        Paste a screenshot (<kbd>{mod}V</kbd>) or drop an image file onto a page. You're asked for a title and a
        source, and the picture is saved in <code>images</code>. If the source is a web address, the caption links
        to it. Click the picture to enlarge it.
      </p>
      <figure>
        <img src="/tutorial/image.png" alt="A topic showing the front of a building, with its source and a cited document" />
        <figcaption>A photo whose caption links to where it came from.</figcaption>
      </figure>
      <p>
        To write after an image (or any card), click beside it or arrow onto it: a short line under the card shows
        where you are, and typing starts a new paragraph there.
      </p>

      <h2>Writing</h2>
      <ul>
        <li><kbd>{mod}B</kbd> and <kbd>{mod}I</kbd> turn bold and italic on and off.</li>
        <li><kbd>{mod}K</kbd> makes the selected text a link (inside a link, it edits it).</li>
        <li>Type <kbd>[</kbd><kbd>]</kbd> to add a footnote. Footnotes show as small numbers; click one to edit it.</li>
        <li>Text pasted from web pages and Word keeps its bold, links, lists and tables. Headings in it become sub-topics.</li>
        <li>Markdown shows formatted; the raw text appears only where your cursor is.</li>
      </ul>
      <figure>
        <img src="/tutorial/footnote.png" alt="The footnote editor open over a topic" />
        <figcaption>Editing a footnote.</figcaption>
      </figure>

      <h2>Markdown: lists, quotes and the rest</h2>
      <p>
        A topic's text is Markdown: plain text where a few marks add formatting. Bold, italics, links, code and
        tables are drawn formatted. Lists, quotes and rules keep their marks on screen, dimmed, so the page reads
        cleanly and stays easy to edit. Exports turn all of it into real formatting.
      </p>
      <figure>
        <img src="/tutorial/markdown.png" alt="A topic with a numbered list, a quotation, a bulleted list, code and a rule" />
        <figcaption>A numbered list, a quotation, a bulleted list with a nested item, code, a rule.</figcaption>
      </figure>
      <table class="md">
        <thead><tr><th>Type</th><th>For</th></tr></thead>
        <tbody>
          <tr><td><code>- item</code> or <code>* item</code></td><td>a bulleted list; indent two spaces to nest one inside another</td></tr>
          <tr><td><code>1. item</code></td><td>a numbered list</td></tr>
          <tr><td><code>&gt; text</code></td><td>a quotation, such as what someone told you; start each line with <code>&gt;</code></td></tr>
          <tr><td><code>**bold**</code>, <code>*italic*</code></td><td>emphasis (or <kbd>{mod}B</kbd>, <kbd>{mod}I</kbd>)</td></tr>
          <tr><td><code>~~struck out~~</code></td><td>a line through: done, or since disproved</td></tr>
          <tr><td><code>`PSN-2022-0117`</code></td><td>code: case numbers, references, anything to copy exactly</td></tr>
          <tr><td><code>[text](https://…)</code></td><td>a link (or <kbd>{mod}K</kbd>); <kbd>{mod}</kbd>-click one to open it</td></tr>
          <tr><td><code>| a | b |</code> rows, with <code>|---|---|</code> after the first</td><td>a table, drawn as a grid; click into it to edit the text</td></tr>
          <tr><td><code>---</code> on its own line</td><td>a horizontal rule, to separate parts of a topic</td></tr>
          <tr><td><code>```</code> on the lines before and after</td><td>a block of text kept exactly as typed</td></tr>
        </tbody>
      </table>
      <p>
        Leave an empty line before a list, quote or table, so it doesn't run into the paragraph above. Headings are
        the one Markdown feature that works differently: <code>#</code> at the start of a line makes a new topic
        rather than a heading. To start a line with a literal <code>#</code>, type <code>\#</code>.
      </p>

      <h2>Search and find</h2>
      <p>
        <kbd>{mod}G</kbd> (or <kbd>/</kbd>) searches everything: titles, text and the contents of documents.
        Results appear as you type. <kbd>Tab</kbd> narrows them to topics, documents, or what's under the topic you
        have open. <kbd>Enter</kbd> opens a result on the left, <kbd>Shift</kbd>-<kbd>Enter</kbd> on the right, with
        the cursor on the match.
      </p>
      <figure>
        <img src="/tutorial/search.png" alt="Search results for “pell street” across topics and documents" />
        <figcaption>One search across topics and documents.</figcaption>
      </figure>
      <p><kbd>{mod}F</kbd> finds within the page you have open, highlighting every match.</p>
      <figure>
        <img src="/tutorial/find.png" alt="Find in page, with a match highlighted" />
        <figcaption>Find in page: <kbd>Enter</kbd> for the next match, <kbd>Esc</kbd> to stop there.</figcaption>
      </figure>

      <h2>Safety nets</h2>
      <ul>
        <li>Everything saves as you type. <kbd>{mod}S</kbd> saves at once if you want to be sure.</li>
        <li><b>History…</b> (right-click a topic) shows earlier versions and puts one back.</li>
        <li>Deleted and merged topics are kept in the <code>history</code> folder.</li>
        <li>If a topic was changed on two computers at once, Wireframe shows both versions and lets you choose.</li>
        <li><b>Export…</b> writes a topic and everything under it as one Markdown, Word, HTML or PDF document.</li>
      </ul>

      <h2>Every shortcut</h2>
      <p>The <b>Help</b> button at the bottom of the outline lists them all.</p>
      <figure>
        <img src="/tutorial/help.png" alt="The keyboard shortcuts list" />
      </figure>

      <p class="end">
        <button class="primary" onclick={onstart ?? onclose}>{onstart ? "Choose a folder to start…" : "Back to work"}</button>
      </p>
    </article>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 300;
    background: color-mix(in srgb, black 35%, transparent);
    display: flex;
    justify-content: center;
    padding: 2.5rem 1rem;
  }
  .sheet {
    width: 54rem;
    max-width: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 10px 40px color-mix(in srgb, black 30%, transparent);
    min-height: 0;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 1ch;
    padding: 0.7rem 1.2rem;
    border-bottom: 1px solid var(--border);
  }
  .name { font-weight: 600; letter-spacing: 0.15em; }
  .sub { color: var(--fg-muted); }
  .hint { margin-left: auto; color: var(--fg-muted); font-size: 0.8em; }
  .close { border: none; padding: 0 0.3em; font-size: 1.3em; line-height: 1; color: var(--fg-muted); }
  .close:hover { color: var(--fg); background: none; }
  article {
    overflow-y: auto;
    padding: 1.5rem 2.2rem 2.5rem;
    line-height: 1.65;
    user-select: text;
  }
  h1 { font-size: 1.35em; margin: 0 0 0.8rem; }
  h2 {
    font-size: 1.05em;
    margin: 2.2rem 0 0.5rem;
    padding-top: 1rem;
    border-top: 1px solid var(--border);
  }
  .lead { font-size: 1.05em; }
  p, li { max-width: 46rem; }
  ul { padding-left: 1.4rem; }
  li { margin: 0.3rem 0; }
  code { background: var(--bg-alt); padding: 0 0.25em; }
  kbd {
    font: inherit;
    font-size: 0.88em;
    padding: 0 0.35em;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    border-radius: 3px;
    background: var(--bg-alt);
    white-space: nowrap;
  }
  table.md {
    border-collapse: collapse;
    margin: 0.8rem 0 1rem;
    font-size: 0.9em;
    max-width: 46rem;
  }
  .md th, .md td {
    border: 1px solid var(--border);
    padding: 0.3rem 0.7rem;
    text-align: left;
    vertical-align: top;
  }
  .md th { background: var(--bg-alt); }
  .md td:first-child { width: 45%; }
  figure { margin: 1.2rem 0 1.4rem; }
  figure img {
    display: block;
    max-width: 100%;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  figure.narrow img { max-width: 16rem; }
  figcaption { margin-top: 0.4rem; color: var(--fg-muted); font-size: 0.85em; }
  .primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg);
    padding: 0.4em 1.1em;
  }
  .primary:hover { background: color-mix(in srgb, var(--accent) 85%, black); }
  .end { margin-top: 2.5rem; }
</style>
