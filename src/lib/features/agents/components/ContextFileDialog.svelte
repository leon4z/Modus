<script>
  // Purpose: Read a rule file or an MCP server over the Agents page.
  import { PlugZap, ScrollText } from "lucide-svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import { buildMcpEntries, listMcpConfigSources, readMcpServerConfigFragment } from "$lib/features/mcp/index.js";
  import { readRuleContent } from "$lib/features/rules/index.js";
  import { DocumentView } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";

  /** @type {{ kind: "rules" | "mcp", item: any, agent: any, onClose: () => void, onEdit: () => void }} */
  let { kind, item, agent, onClose, onEdit } = $props();

  async function read() {
    if (kind === "rules") return (await readRuleContent(item.path)).content;
    const sources = await listMcpConfigSources(agent.id);
    const entries = buildMcpEntries(sources, agent.id, agent.capabilities);
    const entry = entries.find((/** @type {any} */ row) => row.path === item.path && row.label === item.name);
    if (!entry) throw $t("agents.detail.gone");
    return (await readMcpServerConfigFragment(agent.id, entry.sourceId, item.name)).content;
  }
</script>

<DetailDialog title={item.name} subtitle={agent.name} {onClose}>
  {#snippet icon()}{#if kind === "rules"}<ScrollText size={18} strokeWidth={1.8} />{:else}<PlugZap size={18} strokeWidth={1.8} />{/if}{/snippet}
  {#snippet actions()}
    <button type="button" class="file-viewer-btn" onclick={onEdit}>{$t(`agents.detail.edit_${kind}`)}</button>
  {/snippet}
  <DocumentView file={item.path} label={formatPath(item.path)} {read} explain={(cause) => $t("agents.failed", { err: String(cause) })} />
</DetailDialog>
