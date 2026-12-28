// Purpose: Read a rule an MCP server or a hook together with the way to change it, whoever owns the file.
import { buildMcpEntries, listMcpConfigSources, readMcpServerConfigFragment, removeMcpServer, saveMcpServerConfigFragment } from "$lib/features/mcp/index.js";
import { previewRuleChange, readRuleContent, writeRule } from "$lib/features/rules/index.js";
import { readAgentHook, readAgentItem, removeAgentHook, saveAgentItem } from "../api/agents.js";
import { readConfigFile, saveConfigFile } from "../api/configFiles.js";

/**
 * `save` resolves to the item as it now is, or to `null` when the user decides against it.
 * It is missing when the item is only for reading. `remove` resolves to the backup of the file, or to `null` when it went to the Trash.
 * @typedef {{ content: string, save?: (content: string) => Promise<Opened | null>, remove?: () => Promise<string | null> }} Opened
 */

/**
 * The user's own files keep the checks of the pages they belong to.
 * @param {{ kind: string, item: any, agent: any, project: string | null, confirm: (preview: any, opened: any) => Promise<boolean> }} options
 * @returns {Promise<Opened>}
 */
export async function openItem({ kind, item, agent, project, confirm }) {
  if (kind === "config") {
    const { content, editable, revision } = await readConfigFile(agent.id, item.id);
    return ownConfig(agent.id, item.id, content || "", editable ? revision : null);
  }
  if (kind === "hooks") {
    const content = await readAgentHook(agent.id, project, item);
    return item.removable ? { content, remove: () => removeAgentHook(agent.id, project, item) } : { content };
  }
  if (item.origin !== "personal") {
    return listed(agent.id, project, kind, item, await readAgentItem(agent.id, project, kind, item));
  }
  return kind === "rules" ? ownRule(agent.id, item.path, confirm) : ownServer(agent, item);
}

/** @param {string} toolId @param {string | null} project @param {string} kind @param {any} item @param {{ content: string, revision: string | null }} opened @returns {Opened} */
function listed(toolId, project, kind, item, { content, revision }) {
  if (!project || !revision) return { content };
  return {
    content,
    save: async (next) => listed(toolId, project, kind, item, await saveAgentItem(toolId, project, kind, item, next, revision)),
  };
}

/** @param {string} toolId @param {string} path @param {(preview: any, opened: any) => Promise<boolean>} confirm @returns {Promise<Opened>} */
async function ownRule(toolId, path, confirm) {
  const { content, identity } = await readRuleContent(path);
  // The same check a save runs. Imported files, for example, belong to no location Modus writes to.
  const writable = await previewRuleChange(toolId, path, "save", content)
    .then((/** @type {any} */ preview) => Boolean(identity) && preview?.identity === identity && !preview.blocked, () => false);
  return ownRuleAt(toolId, path, confirm, content, writable ? identity : null);
}

/** @param {string} toolId @param {string} path @param {(preview: any, opened: any) => Promise<boolean>} confirm @param {string} content @param {string | null} identity @returns {Opened} */
function ownRuleAt(toolId, path, confirm, content, identity) {
  if (!identity) return { content };
  return {
    content,
    save: async (next) => {
      const preview = await previewRuleChange(toolId, path, "save", next);
      if (!(await confirm(preview, { identity }))) return null;
      return ownRuleAt(toolId, path, confirm, next, await writeRule(toolId, path, next, content, preview.revision));
    },
  };
}

/** @param {any} agent @param {any} item @returns {Promise<Opened>} */
async function ownServer(agent, item) {
  const sources = await listMcpConfigSources(agent.id);
  const [entry, another] = buildMcpEntries(sources, agent.id, agent.capabilities)
    .filter((/** @type {any} */ row) => row.path === item.path && row.label === item.name);
  if (!entry) throw "item_gone";
  const fragment = await readMcpServerConfigFragment(agent.id, entry.sourceId, item.name);
  // A file can hold the name in two sections. The MCP page tells them apart.
  return ownServerAt(agent.id, entry.sourceId, item.name, fragment.content, fragment.editable ? fragment.revision : null, !another);
}

/** @param {string} toolId @param {string} sourceId @param {string} name @param {string} content @param {string | null | undefined} revision @param {boolean} removable @returns {Opened} */
function ownServerAt(toolId, sourceId, name, content, revision, removable) {
  if (!revision) return { content };
  return {
    content,
    ...(removable ? { remove: () => removeMcpServer(toolId, sourceId, name, revision) } : {}),
    save: async (next) => {
      const saved = await saveMcpServerConfigFragment(toolId, sourceId, name, next, revision);
      return ownServerAt(toolId, sourceId, name, saved.content ?? next, saved.revision, removable);
    },
  };
}


/** @param {string} toolId @param {string} fileId @param {string} content @param {string | null | undefined} revision @returns {Opened} */
function ownConfig(toolId, fileId, content, revision) {
  if (!revision) return { content };
  return {
    content,
    save: async (next) => ownConfig(toolId, fileId, next, (await saveConfigFile(toolId, fileId, next, revision)).revision),
  };
}
