<script>
  import { onMount } from "svelte";
  import { Folder, X } from "lucide-svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { holdUnsavedChanges } from "$lib/shared/unsavedChanges.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { skillDestinations, createLocalSkill } from "../api/skills.js";

  /** @type {{tools:any[], items:any[], initialId:string, onClose:()=>void, onCreated:(path:string)=>Promise<void>}} */
  let { tools, items, initialId, onClose, onCreated } = $props();
  let destinations = $state(/** @type {any[]} */ ([]));
  let selected = $state(-1);
  let destination = $derived(destinations[selected]);
  let name = $state("");
  let description = $state("");
  let content = $state("");
  let editor = $state(false);
  let discard = $state(false);
  let pending = $state(true);
  let error = $state("");
  let valid = $derived(/^[a-z0-9]+(-[a-z0-9]+)*$/.test(name) && name.length <= 64);
  let path = $derived(destination && valid ? destination.root + "/" + name + "/SKILL.md" : "");
  /** @param {string} id */
  function label(id) {
    return id === "generic" ? $t("skills.viewer.source_shared") : tools.find(tool => tool.id === id)?.name || id;
  }
  onMount(() => {
    skillDestinations().then((/** @type {any[]} */ rows) => {
      destinations = rows.filter(row => row.id === "generic" || tools.some(tool => tool.id === row.id));
      selected = destinations.findIndex(row => row.id === initialId);
    }).catch((/** @type {unknown} */ e) => error = String(e)).finally(() => pending = false);
  });
  $effect(() => (name || description || content ? holdUnsavedChanges() : undefined));
  function close() {
    if (pending && editor) return;
    if (discard) discard = false;
    else if (name || description || content) discard = true;
    else onClose();
  }
  async function submit() {
    if (pending || !destination || !valid || !description.trim() || discard) return;
    if (!editor) {
      content = "---\nname: " + JSON.stringify(name) + "\ndescription: " + JSON.stringify(description.trim()) + "\n---\n\n# " + name + "\n\n";
      editor = true;
      return;
    }
    pending = true;
    try {
      const result = await createLocalSkill(destination.id, destination.root, name, content);
      await onCreated(result);
    } catch (e) {
      error = ["skill_exists","invalid_skill","unsafe_path"].includes(String(e)) ? $t("skills.ui." + String(e)) : String(e);
    } finally { pending = false; }
  }
</script>

<svelte:window onkeydown={e => { if (e.key === "Escape") close(); }} />
<div class="veil" role="dialog" aria-modal="true" aria-label={$t("skills.ui.new")}>
  <form class:editor onsubmit={e => {e.preventDefault(); submit();}}>
    <header>{$t("skills.ui.new")}<button type="button" aria-label={$t("skills.viewer.cancel")} onclick={close}><X size={17}/></button></header>
    <div class="identity">
      {#if (destination?.id || initialId) === "generic"}<Folder size={21}/>{:else}<ToolIcon toolId={destination?.id || initialId} size={22}/>{/if}
      {label(destination?.id || initialId)}
    </div>
    <label>{$t("skills.ui.location")}
      <select class="select-field" bind:value={selected} disabled={pending} onchange={() => error = ""}>
        {#if !destination}<option value={-1} disabled>{pending ? "…" : $t("skills.ui.noTarget")}</option>{/if}
        {#each destinations as row,i}<option value={i}>{label(row.id)} · {row.root}</option>{/each}
      </select>
    </label>
    {#if editor}
      <label>SKILL.md<textarea class="text-field code" spellcheck="false" bind:value={content} disabled={pending} oninput={() => error = ""}></textarea></label>
    {:else}
      <label>{$t("skills.ui.name")}<input class="text-field" bind:value={name} placeholder="code-review" maxlength="64"/></label>
      {#if name && !valid}<small>{$t("skills.ui.invalid")}</small>{/if}
      <label>{$t("skills.ui.desc")}<textarea class="text-field" bind:value={description} rows="3" placeholder={$t("skills.ui.hint")}></textarea></label>
    {/if}
    {#if path}<code>{path}</code>{/if}
    {#if items.some(item => item.name === name)}<small>{$t("skills.ui.same")}</small>{/if}
    {#if error}<small role="alert">{error}</small>{/if}
    {#if discard}
      <footer><span>{$t("global.unsaved.discard")}</span><button type="button" onclick={close}>{$t("skills.viewer.cancel")}</button><button type="button" onclick={onClose}>{$t("skills.ui.drop")}</button></footer>
    {:else}
      <footer><button type="button" onclick={close}>{$t("skills.viewer.cancel")}</button>
        <button class="primary" disabled={pending || !destination || !valid || !description.trim() || (editor && !content.trim())}>{$t(editor ? "skills.viewer.save" : "skills.ui.next")}</button></footer>
    {/if}
  </form>
</div>
<style>
  .veil { position:fixed; inset:0; background: var(--overlay-bg); display:grid; place-items:center; z-index:1100 }
  form { box-sizing:border-box; width:min(430px,94vw); max-height:92vh; overflow:auto; display:grid; gap:15px; padding:20px; border-radius: var(--radius-window); background: var(--bg-modal); color:var(--color-text-main); box-shadow: var(--shadow-modal); font-size:12px }
  form.editor { width:min(730px,94vw) }
  header,.identity,footer { display:flex; align-items:center; gap:9px; font-weight:600 }
  header { justify-content:space-between; font-size:15px }
  header button { display:flex; background:none; padding:4px; color:var(--color-text-muted) }
  label { display:grid; gap:6px; min-width:0 }
  textarea.code { height:42vh; font:13px/1.65 var(--font-mono) }
  small,code { overflow-wrap:anywhere; font-size:11px; color:var(--color-text-muted) }
  small { color:var(--color-warning) }
  footer { justify-content:flex-end; margin-top:6px }
  button { background:var(--bg-subtle); color:inherit; border:none; border-radius:8px; padding:9px 14px; cursor:pointer; font:inherit }
  .primary { background: var(--accent); color: var(--accent-contrast);}
  button:disabled { opacity:.45; cursor:default }
</style>
