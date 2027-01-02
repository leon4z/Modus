<script>
  // Purpose: Read anything listed on the Agents page over it, and edit a rule, a server or a configuration file there.
  import { Blocks, Pencil, PlugZap, ScrollText, Settings2, Webhook } from "lucide-svelte";
  import ConfirmDialog from "$lib/shared/components/ConfirmDialog.svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import { removalErrorKey } from "$lib/features/mcp/index.js";
  import { confirmImpact, readRuleContent } from "$lib/features/rules/index.js";
  import { DocumentView, listSkillFiles, readSkillFile } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { confirmDiscard, holdUnsavedChanges } from "$lib/shared/unsavedChanges.js";
  import { fileRows } from "$lib/shared/utils/fileRows.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { hookTitle, skillFolder } from "../domain/agentContext.js";
  import { openItem } from "../domain/editableItem.js";
  import ContentSearch from "$lib/shared/components/ContentSearch.svelte";

  /** `owner` is who the file belongs to: the agent, or one of its members. @type {{ owner: string, kind: "rules" | "skills" | "mcp" | "hooks" | "config", item: any, agent: any, project: string | null, onClose: () => void, onManage: () => void, onSaved: () => void, onRemovePlugin?: (() => void) | null, ownPlugin?: boolean }} */
  let { owner, kind, item, agent, project, onClose, onManage, onSaved, onRemovePlugin = null, ownPlugin = false } = $props();

  const ICONS = { rules: ScrollText, skills: Blocks, mcp: PlugZap, hooks: Webhook, config: Settings2 };
  let Icon = $derived(ICONS[kind]);
  let own = $derived(item.origin === "personal");
  let managed = $derived(own && (kind === "rules" || kind === "mcp"));
  let source = $derived(item.plugin ? $t("agents.mcp.from_plugin", { name: item.plugin }) : own ? item.client || "" : $t(`agents.origin.${item.origin}`));

  // A command of Claude Code is a single file without a folder of its own.
  let folder = $derived(kind === "skills" && item.path.endsWith("/SKILL.md") ? skillFolder(item) : "");
  let files = $state.raw(/** @type {{ path: string }[]} */ ([]));
  let file = $state("SKILL.md");
  let folded = $state(/** @type {Record<string, boolean>} */ ({}));
  // An MCP server or a hook written into a plugin's own description has no file name to go by.
  let shown = $derived(folder ? file : (kind === "mcp" || kind === "hooks") && !/\.\w+$/.test(item.path) ? "settings.json" : item.path);

  $effect(() => {
    if (!folder) return;
    let gone = false;
    // Without the list, the main document can still be read.
    void listSkillFiles(folder).catch(() => []).then((found) => {
      if (!gone) files = found.filter((/** @type {any} */ row) => !row.is_dir).map((/** @type {any} */ row) => ({ path: row.relative_path }));
    });
    return () => { gone = true; };
  });

  /** @type {any} */
  let confirmDialog = $state(null);
  let opened = $state.raw(/** @type {import("../domain/editableItem.js").Opened | null} */ (null));
  // Counts what has been read, so the reading view starts again after a change.
  let version = $state(0);
  let editing = $state(false);
  let draft = $state("");
  let saving = $state(false);
  let saved = $state(false);
  let problem = $state("");
  let removed = $state(false);
  /** Stays empty when the entry is in the Trash instead. */
  let backup = $state("");
  /** @type {any} */
  let search = $state(null);
  let found = $state({ query: "", index: 0, version: 0 });
  let dirty = $derived(editing && draft !== opened?.content);

  $effect(() => (dirty ? holdUnsavedChanges() : undefined));

  export function focusSearch() {
    search?.focus();
  }

  /** @param {string} path */
  async function read(path) {
    if (kind === "skills") return folder ? readSkillFile(folder, path) : (await readRuleContent(item.path)).content;
    opened ??= await openItem({ kind, item, agent: { ...agent, id: owner }, project, confirm: (preview, before) => confirmImpact($t, confirmDialog, preview, before) });
    return opened.content;
  }

  function edit() {
    draft = opened?.content || "";
    problem = "";
    saved = false;
    editing = true;
  }

  function cancel() {
    editing = false;
    // After a refused save, the file may no longer be what the draft started from.
    if (problem) opened = null;
    problem = "";
    version += 1;
  }

  async function save() {
    if (saving || !dirty || !opened?.save) return;
    saving = true;
    const sent = draft;
    try {
      const next = await opened.save(sent);
      problem = "";
      if (!next) return;
      opened = next;
      onSaved();
      // What was typed in the meantime is not in the file yet.
      if (draft !== sent) return;
      editing = false;
      saved = true;
      version += 1;
    } catch (cause) {
      problem = String(cause) === "configuration_changed" ? $t("global.msg.configuration_changed") : known(cause) || String(cause);
    } finally {
      saving = false;
    }
  }

  /** What the question before removing says, and what follows it. */
  function removal() {
    const path = formatPath(item.path);
    if (kind !== "hooks") {
      return {
        title: $t("mcp.panel.remove_title", { name: item.name, tool: agent.name }), label: $t("mcp.panel.remove"),
        message: $t("mcp.panel.remove_message", { path }), done: $t("mcp.panel.remove_success", { name: item.name }),
      };
    }
    const folder = item.removable === "folder";
    const parts = folder
      ? [$t("agents.hooks.delete_folder", { path: path.replace(/\/[^/]*$/, "") })]
      : [$t("agents.hooks.delete_entry", { path, events: hookTitle($t, item, Infinity) }), $t("agents.hooks.delete_returns")];
    return {
      title: $t("agents.hooks.delete_title", { name: item.name, tool: agent.name }), label: $t("agents.hooks.delete"),
      message: parts.join("\n\n"), done: $t("agents.hooks.deleted", { name: item.name }),
    };
  }

  /** @param {unknown} cause */
  function removalProblem(cause) {
    if (kind !== "hooks") return $t(removalErrorKey(cause), { err: String(cause) });
    if (cause === "configuration_changed") return $t("global.msg.configuration_changed");
    if (cause === "mcp_not_preserved") return $t(agent.id === "codex" ? "agents.hooks.delete_not_preserved_codex" : "agents.hooks.delete_not_preserved");
    return known(cause) || $t("agents.hooks.delete_failed", { err: String(cause) });
  }

  async function remove() {
    const current = opened;
    if (saving || !current?.remove) return;
    const agreed = await confirmDialog.show({
      title: removal().title,
      preview: { message: removal().message },
      confirmLabel: removal().label,
      variant: "danger",
    });
    if (!agreed || saving || opened !== current) return;
    saving = true;
    problem = "";
    saved = false;
    try {
      backup = (await current.remove()) || "";
      removed = true;
      onSaved();
    } catch (cause) {
      problem = removalProblem(cause);
    } finally {
      saving = false;
    }
  }

  async function close() {
    if (!saving && await confirmDiscard(dirty)) onClose();
  }

  /** @param {unknown} cause */
  function known(cause) {
    if (cause === "hook_gone") return $t("agents.detail.hook_gone");
    if (cause === "read_only") return $t("agents.detail.read_only");
    return cause === "item_gone" ? $t("agents.detail.gone") : "";
  }

  /** @param {unknown} cause */
  function explain(cause) {
    return known(cause) || $t("agents.failed", { err: String(cause) });
  }
</script>

<DetailDialog title={item.name} subtitle={[agent.name, source].filter(Boolean).join(" · ")} onClose={close}>
  {#snippet icon()}<Icon size={18} strokeWidth={1.8} />{/snippet}
  {#snippet actions()}
    {#if removed}
      <button type="button" class="file-viewer-primary-btn" onclick={close}>{$t("discover.done")}</button>
    {:else}
      {#if kind === "config" && opened}<ContentSearch bind:this={search} bind:target={found} content={editing ? draft : opened.content} />{/if}
      {#if editing}
        {#if dirty}<span class="status dirty">{$t("rules.editor.unsaved")}</span>{/if}
        <button type="button" class="file-viewer-btn" onclick={cancel} disabled={saving}>{$t("rules.editor.cancel")}</button>
        <button type="button" class="file-viewer-primary-btn" onclick={save} disabled={saving || !dirty}>{$t(saving ? "rules.editor.saving" : "rules.editor.save")}</button>
      {:else}
        {#if saved}<span class="status" role="status">{$t("agents.detail.saved")}</span>{/if}
        {#if opened?.save}
          <button type="button" class="file-viewer-btn" onclick={edit}><Pencil size={14} strokeWidth={1.8} />{$t("rules.editor.edit")}</button>
        {/if}
        {#if onRemovePlugin}<button type="button" class="file-viewer-btn" onclick={onRemovePlugin}>{$t(ownPlugin ? "agents.plugins.delete_whole" : "agents.plugins.remove_whole")}</button>{/if}
        {#if opened?.remove}<button type="button" class="file-viewer-btn" onclick={remove} disabled={saving}>{removal().label}</button>{/if}
        <FileLocationMenu path={item.path} page={managed ? { label: $t(`agents.detail.page_${kind}`), open: onManage } : null} />
      {/if}
    {/if}
  {/snippet}
  {#if removed}
    <PrimaryState message={removal().done} detail={backup ? $t("mcp.panel.remove_backup", { path: formatPath(backup) }) : $t("agents.hooks.in_trash")} />
  {:else}
    {#if problem && !editing}<p class="problem top" role="alert">{problem}</p>{/if}
    <div class="content">
      {#if files.length > 1}
        <div class="files">
          <FileWorkspaceNavigation
            title={$t("discover.files", { count: files.length })}
            items={fileRows(files, file, folded)}
            onToggle={(/** @type {any} */ row) => (folded[row.path] = row.expanded)}
            onSelect={(/** @type {any} */ row) => (file = row.path)}
          />
        </div>
      {/if}
      {#if editing}
        <div class="editor">
          <p class="path" title={formatPath(item.path)}>{formatPath(item.path)}</p>
          {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
          <ContentEditor
            bind:value={draft} originalValue={opened?.content || ""} editing filename={shown} {saving} ariaLabel={item.name}
            fill={true} minHeight="0" framed={false} showModeToggle={false} showActions={false} showFooter={false} onSave={save}
            externalSearchQuery={found.query} externalSearchMatchIndex={found.index} externalSearchVersion={found.version}
          />
        </div>
      {:else}
        {#key version}
          <DocumentView file={shown} label={formatPath(folder ? `${folder}/${file}` : item.path)} {read} {explain} images={own} search={found} />
        {/key}
      {/if}
    </div>
  {/if}
</DetailDialog>

<ConfirmDialog bind:this={confirmDialog} layer="nested" />

<style>
  .content { display: flex; flex: 1; min-height: 0; --file-viewer-header-height: 48px; }
  .files { display: flex; flex: none; width: 230px; min-height: 0; border-right: 1px solid var(--border-color); }
  .editor { display: flex; flex: 1; flex-direction: column; min-width: 0; min-height: 0; }
  .path {
    flex: none; height: 48px; margin: 0; padding: 0 20px; box-sizing: border-box; overflow: hidden; line-height: 48px;
    text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--color-text-muted);
  }
  .problem { margin: 0; padding: 0 20px 8px; font-size: 12px; color: var(--color-danger); }
  .problem.top { padding-top: 12px; }
  .status { font-size: 12px; color: var(--color-text-muted); white-space: nowrap; }
  .status.dirty { color: var(--color-warning); }
</style>
