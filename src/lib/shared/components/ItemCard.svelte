<script>
  // Purpose: One card in a `card-grid`: what something is, where it comes from, what it does, and what needs attention.
  import LetterMark from "./LetterMark.svelte";
  import Tooltip from "./Tooltip.svelte";

  /**
   * The whole card opens the item. Buttons in `byline`, `end` and a `note` with an action keep their own.
   * @type {{
   *   name: string, seed?: string, by?: string, text?: string, disabled?: boolean, onOpen: () => void,
   *   note?: { text: string, hint?: string, warning?: boolean, onClick?: () => void } | null,
   *   mark?: import("svelte").Snippet, byline?: import("svelte").Snippet, end?: import("svelte").Snippet,
   * }}
   */
  let { name, seed = name, by = "", text = "", disabled = false, onOpen, note = null, mark = undefined, byline = undefined, end = undefined } = $props();

  const id = $props.id();

  /** Icons with a tooltip lie above the name's click area. @param {MouseEvent} event */
  function onclick(event) {
    if (!disabled && event.target instanceof Element && !event.target.closest("button")) onOpen();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (The name is a button for the keyboard.) -->
<li class="item-card" class:disabled {onclick}>
  <div class="head">
    {#if mark}{@render mark()}{:else}<LetterMark {name} {seed} />{/if}
    <div class="titles">
      <button type="button" class="name" title={name} aria-describedby="{id}-by {id}-foot" {disabled} onclick={onOpen}>{name}</button>
      <span class="by" id="{id}-by" title={by || undefined}>{#if byline}{@render byline()}{:else}{by}{/if}</span>
    </div>
  </div>
  <p>{text}</p>
  {#if note || end}
    <div class="foot" id="{id}-foot">
      {#if note}
        <span class="note" class:warning={note.warning}>
          <Tooltip label={note.hint || ""} placement="top-start" maxWidth="200px">
            {#if note.onClick}
              <button type="button" aria-label={note.hint || note.text} onclick={note.onClick}>{note.text}</button>
            {:else}
              <span class="words" title={note.hint ? undefined : note.text}>{note.text}</span>
            {/if}
          </Tooltip>
        </span>
      {/if}
      {#if end}<div class="end">{@render end()}</div>{/if}
    </div>
  {/if}
</li>

<style>
  li { position: relative; display: flex; flex-direction: column; min-width: 0; padding: 14px 14px 10px; border-radius: var(--radius-panel); background: var(--bg-group); list-style: none; }
  li::before { content: ""; position: absolute; inset: 0; border-radius: inherit; background: var(--bg-hover); opacity: 0; transition: opacity 0.12s ease; pointer-events: none; }
  li:hover:not(.disabled)::before { opacity: 1; }
  /* A tooltip reaches over the card above. */
  li:hover, li:focus-within { z-index: 2; }
  .disabled { opacity: 0.65; }
  .head { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .titles { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .name, .by, .words { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; font-weight: 600; text-align: left; cursor: pointer; }
  .name:disabled { cursor: default; }
  .name::after { content: ""; position: absolute; inset: 0; border-radius: var(--radius-panel); }
  .name:focus-visible { outline: none; }
  .name:focus-visible::after { box-shadow: var(--focus-ring); }
  .by, .note { font-size: 11px; color: var(--color-text-muted); }
  .by:empty { display: none; }
  p { flex: 1; margin: 10px 0 8px; font-size: 12px; line-height: 1.6; color: var(--color-text-main); overflow-wrap: anywhere;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 28px; }
  .note { position: relative; z-index: 1; display: flex; min-width: 0; }
  .note.warning { color: var(--color-warning); }
  .note button { overflow: hidden; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  .note button:hover, .note button:focus-visible { text-decoration: underline; }
  .end { position: relative; z-index: 1; display: flex; flex: none; align-items: center; margin-left: auto; cursor: pointer; }
  @media (prefers-reduced-motion: reduce) { li::before { transition: none; } }
</style>
