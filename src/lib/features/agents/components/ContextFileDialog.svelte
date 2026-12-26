<script>
  // Purpose: Read a rule, a skill or an MCP server over the Agents page, without changing it.
  import { Blocks, PlugZap, ScrollText } from "lucide-svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import { buildMcpEntries, listMcpConfigSources, readMcpServerConfigFragment } from "$lib/features/mcp/index.js";
  import { readRuleContent } from "$lib/features/rules/index.js";
  import { DocumentView, listSkillFiles, readSkillFile } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { fileRows } from "$lib/shared/utils/fileRows.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { readAgentServer } from "../api/agents.js";
  import { skillFolder } from "../domain/agentContext.js";

  /** @type {{ kind: "rules" | "skills" | "mcp", item: any, agent: any, project: string | null, onClose: () => void, onEdit: () => void }} */
  let { kind, item, agent, project, onClose, onEdit } = $props();

  const ICONS = { rules: ScrollText, skills: Blocks, mcp: PlugZap };
  let Icon = $derived(ICONS[kind]);
  let own = $derived(item.origin === "personal");
  let editable = $derived(own && kind !== "skills");
  let source = $derived(item.plugin ? $t("agents.mcp.from_plugin", { name: item.plugin }) : own ? "" : $t(`agents.origin.${item.origin}`));

  // A command of Claude Code is a single file without a folder of its own.
  let folder = $derived(kind === "skills" && item.path.endsWith("/SKILL.md") ? skillFolder(item) : "");
  let files = $state.raw(/** @type {{ path: string }[]} */ ([]));
  let file = $state("SKILL.md");
  let folded = $state(/** @type {Record<string, boolean>} */ ({}));
  // An MCP server written into a plugin's own description has no file name to go by.
  let shown = $derived(folder ? file : kind === "mcp" && !/\.\w+$/.test(item.path) ? "server.json" : item.path);

  $effect(() => {
    if (!folder) return;
    let gone = false;
    // Without the list, the main document can still be read.
    void listSkillFiles(folder).catch(() => []).then((found) => {
      if (!gone) files = found.filter((/** @type {any} */ row) => !row.is_dir).map((/** @type {any} */ row) => ({ path: row.relative_path }));
    });
    return () => { gone = true; };
  });

  async function readServer() {
    if (!own) return readAgentServer(agent.id, project, item);
    const sources = await listMcpConfigSources(agent.id);
    const entries = buildMcpEntries(sources, agent.id, agent.capabilities);
    const entry = entries.find((/** @type {any} */ row) => row.path === item.path && row.label === item.name);
    if (!entry) throw "server_gone";
    return (await readMcpServerConfigFragment(agent.id, entry.sourceId, item.name)).content;
  }

  /** @param {string} path */
  async function read(path) {
    if (kind === "mcp") return readServer();
    return folder ? readSkillFile(folder, path) : (await readRuleContent(item.path)).content;
  }

  /** @param {unknown} cause */
  function explain(cause) {
    return cause === "server_gone" ? $t("agents.detail.gone") : $t("agents.failed", { err: String(cause) });
  }
</script>

<DetailDialog title={item.name} subtitle={[agent.name, source].filter(Boolean).join(" · ")} {onClose}>
  {#snippet icon()}<Icon size={18} strokeWidth={1.8} />{/snippet}
  {#snippet actions()}
    {#if editable}
      <button type="button" class="file-viewer-btn" onclick={onEdit}>{$t(`agents.detail.edit_${kind}`)}</button>
    {:else}
      <FileLocationMenu path={item.path} />
    {/if}
  {/snippet}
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
    <DocumentView file={shown} label={formatPath(folder ? `${folder}/${file}` : item.path)} {read} {explain} images={own} />
  </div>
</DetailDialog>

<style>
  .content { display: flex; flex: 1; min-height: 0; --file-viewer-header-height: 48px; }
  .files { display: flex; flex: none; width: 230px; min-height: 0; border-right: 1px solid var(--border-color); }
</style>
