<script>
  import { onMount } from "svelte";
  import { X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { impactLines } from "../domain/rulePreview.js";

  /** @type {{context: any, busy: boolean, onClose: () => void, onConfirm: (remove: boolean) => void}} */
  let { context, busy, onClose, onConfirm } = $props();
  let tool = $derived(context.target.tool_name || context.target.tool_id);
  let preview = $derived(context.preview);
  let canRemove = $derived(!!preview?.revision && !preview.blocked);
  let remove = $state(false);
  let impact = $derived(remove && canRemove ? impactLines($t, preview) : []);
  /** @type {HTMLDivElement} */
  let dialog;

  onMount(() => dialog.focus());

  /** @param {KeyboardEvent} event */
  function keepFocus(event) {
    if (event.key !== "Tab") return;
    const controls = dialog.querySelectorAll("button:enabled, input:checked:enabled");
    const first = /** @type {HTMLElement} */ (controls[0]);
    const last = /** @type {HTMLElement} */ (controls[controls.length - 1]);
    if (busy || (event.shiftKey ? event.target === first || event.target === dialog : event.target === last)) {
      event.preventDefault();
      (event.shiftKey ? last : first)?.focus();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="overlay" onmousedown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
  <div class="modal stop-sync-modal" role="dialog" aria-modal="true" tabindex="-1"
    aria-labelledby="stop-sync-title" aria-describedby="stop-sync-description"
    bind:this={dialog} onkeydown={keepFocus}>
    <div class="modal-header">
      <h2 class="modal-title" id="stop-sync-title">{$t("rules.managed.leave_title", { tool })}</h2>
      <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={onClose} disabled={busy}>
        <X size={18} />
      </button>
    </div>
    <div class="modal-body">
      <div id="stop-sync-description">
        {$t("rules.managed.leave_desc", { tool })}
        <code>{formatPath(context.target.target_path)}</code>
      </div>
      <div class="choices" role="radiogroup" aria-labelledby="stop-sync-title">
        <label>
          <input type="radio" name="stop-sync-action" bind:group={remove} value={false} disabled={busy}
            aria-labelledby="keep-rules" aria-describedby="keep-hint" />
          <span>
            <strong id="keep-rules">{$t("rules.managed.keep_content")}</strong>
            <span id="keep-hint">{$t("rules.managed.keep_hint", { tool })}</span>
          </span>
        </label>
        <label>
          <input type="radio" name="stop-sync-action" bind:group={remove} value={true} disabled={busy || !canRemove}
            aria-labelledby="remove-rules" aria-describedby="remove-hint" />
          <span>
            <strong id="remove-rules">{$t("rules.managed.remove_block")}</strong>
            <span id="remove-hint">
              {#if !preview}
                {$t("rules.managed.preview_pending")}
              {:else if !preview.revision}
                {$t("rules.managed.remove_unavailable")}
              {:else if preview.blocked}
                {$t("rules.preview." + preview.blocked)}
              {:else}
                {$t("rules.managed.remove_hint")}
              {/if}
            </span>
          </span>
        </label>
      </div>
      {#if context.error}<div role="alert">{context.error}</div>{/if}
      {#if !remove && preview?.tools?.length > 1}
        <div class="shared">{$t("rules.preview.affected")} · {preview.tools.join(", ")}</div>
      {/if}
      {#if remove && canRemove && (impact.length || preview.empties_file)}
        <div class="impact" role="status">
          <strong>{$t(preview.empties_file ? "rules.managed.empty_after_removal" : "rules.managed.removal_impact")}</strong>
          {#each impact as line}<div>{line}</div>{/each}
        </div>
      {/if}
    </div>
    <div class="modal-footer">
      <button type="button" class="btn btn-cancel" onclick={onClose} disabled={busy}>{$t("confirm.cancel")}</button>
      <button type="button" class="btn" class:btn-danger={remove} class:btn-primary={!remove}
        disabled={busy || !preview || (remove && !canRemove)} onclick={() => onConfirm(remove)}>
        {$t(busy ? "rules.managed.leaving" : remove ? "rules.managed.remove_confirm" : "rules.managed.leave")}
      </button>
    </div>
  </div>
</div>

<style>
  .stop-sync-modal { width: min(560px, 90vw); text-align: left; overflow-wrap: anywhere; }
  .stop-sync-modal:focus { outline: none; }
  .modal-body { color: var(--color-text-main); font-size: 13px; line-height: 1.5; }
  code { display: block; margin-top: 4px; font-size: 12px; color: var(--color-text-muted); user-select: text; }
  .choices { margin-top: 16px; border-radius: 12px; overflow: hidden; background: var(--bg-group); }
  label { display: flex; align-items: flex-start; gap: 10px; padding: 12px 14px; cursor: pointer; }
  label + label { border-top: 1px solid var(--border-color); }
  label:has(:checked) { background: var(--bg-hover); }
  label:has(:disabled) { cursor: default; }
  label:has(:disabled) strong { color: var(--color-text-muted); }
  input { flex-shrink: 0; margin: 3px 0 0; accent-color: var(--accent); cursor: inherit; }
  :global([data-theme="dark"]) input { color-scheme: dark; }
  strong { display: block; font-weight: 600; }
  label span span, .shared { display: block; margin-top: 3px; font-size: 12px; color: var(--color-text-muted); }
  .impact, [role="alert"], .shared { margin-top: 14px; font-size: 12px; }
  [role="alert"], .btn-danger { color: var(--color-danger); }
  .impact { display: grid; gap: 6px; padding: 12px 14px; border-radius: 8px; background: var(--bg-group); white-space: pre-line; }
</style>
