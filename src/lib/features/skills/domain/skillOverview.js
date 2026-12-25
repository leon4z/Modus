// Purpose: Turn the inventory into the Skills the pages list and the viewer opens.
import { clientLabelsForPaths } from "$lib/features/tools/index.js";
import { entryMode, normalizeSkillStatus, sharedEntries } from "./skillDomain.js";

/** @param {string} status */
function mapInventoryStatusToMode(status) {
  const normalized = normalizeSkillStatus(status);
  const symlinkStatuses = new Set(["variantInstalledSymlink", "brokenSymlink"]);
  return symlinkStatuses.has(normalized) ? "symlink" : "copy";
}

/** @param {string | null | undefined} status */
function isSkillStatusInstalledLike(status) {
  const normalized = normalizeSkillStatus(status);
  return Boolean(normalized)
    && normalized !== "notInstalled"
    && normalized !== "variantNotInstalled"
    && normalized !== "noVariant"
    && normalized !== "brokenSymlink";
}

/** @param {any} status */
function contentPathForInventoryStatus(status) {
  const pathOrigin = status?.path_origin || status?.pathOrigin;
  const targetPath = status?.symlink_target || status?.symlinkTarget || status?.target_path || status?.targetPath || "";
  if (pathOrigin === "generic" && targetPath) return targetPath;
  return status?.path || targetPath || "";
}

/** @param {any} status */
function usableInventorySource(status) {
  const candidates = [status, ...(Array.isArray(status?.sources) ? status.sources : [])];
  return candidates.find((source) =>
    isSkillStatusInstalledLike(source?.status)
      && typeof contentPathForInventoryStatus(source) === "string"
      && contentPathForInventoryStatus(source).length > 0
  ) || null;
}

/** @param {any[]} statuses */
function primaryPathForToolStatuses(statuses) {
  const source = statuses.map(usableInventorySource).find(Boolean);
  return contentPathForInventoryStatus(source) || "";
}

/**
 * What the Skills page lists. Agents that are not managed are left out.
 * @param {Array<any>} entries @param {string[]} managedIds
 */
export function mapInventoryToOverview(entries, managedIds) {
  const sourceSkills = Array.isArray(entries) ? entries : [];
  return sourceSkills.map((/** @type {any} */ entry) => {
    const toolStatuses = (entry.tool_statuses || entry.toolStatuses || [])
      .filter((/** @type {any} */ status) => managedIds.includes(String(status?.tool_id || status?.toolId)));
    const installed_in = toolStatuses
      .map((/** @type {any} */ ts) => ({ ts, source: usableInventorySource(ts) }))
      .filter((/** @type {any} */ { source }) => Boolean(source))
      .map((/** @type {any} */ { ts, source }) => ({
        tool_id: ts.tool_id || ts.toolId,
        mode: entryMode(source) === "direct" ? "direct" : mapInventoryStatusToMode(source.status),
        path: contentPathForInventoryStatus(source),
        target_path: source.symlink_target || source.symlinkTarget || null,
      }));

    return {
      name: entry.name,
      display_name: entry.display_name || entry.displayName || entry.name,
      sharedSources: entry.sharedSources || entry.shared_sources,
      description: entry.description || "",
      path: primaryPathForToolStatuses(toolStatuses) || sharedEntries(entry)[0]?.path || "",
      installed_in,
      tool_statuses: toolStatuses,
      has_variants: entry.hasVariants || entry.has_variants || [],
      variant_paths: entry.variantPaths || entry.variant_paths || {},
      package: entry.package || null,
    };
  }).filter(inventoryEntryHasSource);
}

/** @param {any} item */
export function hasSharedSkillSource(item) {
  return sharedEntries(item).length > 0;
}

/** @param {any} entry */
function inventoryEntryHasSource(entry) {
  const statuses = entry?.tool_statuses || entry?.toolStatuses || [];
  return hasSharedSkillSource(entry) || statuses.some((/** @type {any} */ status) =>
    (isSkillStatusInstalledLike(status?.status)
      || normalizeSkillStatus(status?.status) === "brokenSymlink")
      && typeof status?.path === "string"
      && status.path.length > 0
  );
}

/**
 * Rows show the display name, which can differ from the directory name.
 * @param {any} a
 * @param {any} b
 */
export function compareByName(a, b) {
  return String(a?.display_name || a?.name || "").localeCompare(String(b?.display_name || b?.name || ""));
}

/**
 * The viewer keeps its place while the entry behind it changes.
 * @param {any} viewing @param {any} entry
 */
export function updateViewedSkill(viewing, entry) {
  return {
    ...viewing,
    display_name: viewing.display_name || entry.display_name || entry.name,
    path: viewing.path || entry.path || "",
    sharedSources: entry.sharedSources,
    installed_in: entry.installed_in || viewing.installed_in || [],
    tool_statuses: entry.tool_statuses || [],
    has_variants: entry.has_variants || viewing.has_variants || [],
    variant_paths: entry.variant_paths || viewing.variant_paths || {},
    package: entry.package || viewing.package || null,
  };
}

/**
 * Compares all visible roots of each tool, not just variants of the open Skill. Filtering the
 * list must not change the scope shown in the viewer.
 * @param {any[]} tools @param {any[]} overview @param {Record<string, any[]>} [listed]
 */
export function clientLabelsForSkills(tools, overview, listed = {}) {
  /** @type {Map<string, Set<string>>} */
  const paths = new Map(tools.map((tool) => [tool.id, new Set()]));
  for (const skill of overview) {
    for (const status of skill.tool_statuses || []) {
      const group = paths.get(status.tool_id || status.toolId);
      if (!group) continue;
      for (const source of status.sources?.length ? status.sources : [status]) {
        if (source.path && (source.path_origin || source.pathOrigin) !== "generic") group.add(source.path);
      }
    }
  }
  return new Map(tools.map((tool) => {
    const group = paths.get(tool.id) || new Set();
    for (const skill of listed[tool.id] || []) {
      if (skill.path && skill.tool_id !== "generic") group.add(skill.path);
    }
    return [tool.id, clientLabelsForPaths(tool, "skill", group)];
  }));
}
