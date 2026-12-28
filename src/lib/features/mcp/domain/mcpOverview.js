// Purpose: Turn per-tool MCP sources into entries and the cross-tool service overview.

const UNREADABLE_STATES = ["malformed", "unreadable", "error"];

/**
 * @param {any[]} sourceList
 * @param {string} toolId
 * @param {any[]} [capabilities]
 */
export function buildMcpEntries(sourceList, toolId, capabilities = []) {
  // The same file can contain distinct server tables (TRAE) or be
  // registered by several clients. Keep the original ID for all writes.
  const seen = new Set();
  return sourceList.flatMap((/** @type {any} */ source) => {
    if (source.state !== "loaded" || !source.servers?.length) return [];
    const cap = capabilities.find((/** @type {any} */ item) => item.id === source.id);
    // Without table metadata the adapter ID is the only safe boundary
    // between separate declarations such as the two Cordis patches.
    const section = cap?.source_path ? cap.source_path.split("#")[1] || ""
      : ["mcpServers", "servers"].includes(source.label) ? source.label : source.id;
    return source.servers.filter((/** @type {any} */ server) => {
      const key = JSON.stringify([source.path || source.id, section, server.name]);
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    }).map((/** @type {any} */ server) => ({
      kind: "server",
      id: `${toolId}:${source.id}:${server.name}`,
      toolId,
      sourceId: source.id,
      sourceLabel: source.label,
      source,
      label: server.name,
      path: source.path,
      format: source.format,
      editable: source.editable,
      exists: source.exists,
      state: source.state,
      server,
    }));
  });
}

/** Why an entry was not removed. @param {unknown} cause */
export function removalErrorKey(cause) {
  if (cause === "configuration_changed") return "global.msg.configuration_changed";
  return cause === "mcp_not_preserved" ? "mcp.panel.remove_not_preserved" : "mcp.panel.remove_failed";
}

/** Host or program only. Paths, queries and arguments can hold credentials. @param {any} server */
export function mcpServerAddress(server) {
  if (server.url) {
    try {
      const { origin, protocol, host } = new URL(server.url);
      return origin === "null" ? `${protocol}//${host}` : origin;
    } catch {
      return server.server_type || "http";
    }
  }
  const command = String(server.command || "");
  if (command && !/\s/.test(command)) return command.split("/").pop() || "stdio";
  return server.server_type || "stdio";
}

/**
 * A tool whose configuration was not fully read is reported as unclear, not as lacking a service.
 * @param {{ tool: any, sources: any[], failed?: boolean }[]} toolSources
 */
export function buildMcpOverview(toolSources) {
  const supported = toolSources.filter(({ sources, failed }) =>
    failed || sources.some((source) => !["unsupported", "unknown"].includes(source.state)));
  const unclear = supported.filter(({ sources, failed }) =>
    failed || sources.some((source) => source.has_warnings || UNREADABLE_STATES.includes(source.state)))
    .map(({ tool }) => tool);
  const unclearIds = new Set(unclear.map((tool) => tool.id));

  /** @type {Map<string, any[]>} */
  const groups = new Map();
  for (const { tool, sources } of supported) {
    for (const entry of buildMcpEntries(sources, tool.id, tool.capabilities)) {
      groups.set(entry.label, [...(groups.get(entry.label) || []), entry]);
    }
  }
  /** @param {any[]} entries */
  const keysOf = (entries) => new Set(entries.map((entry) => entry.server.address_key).filter(Boolean));

  const services = [...groups].map(([name, entries]) => {
    const keys = keysOf(entries);
    const twins = [...groups].filter(([other, items]) =>
      other !== name && items.some((entry) => keys.has(entry.server.address_key)));
    const configuredIds = new Set(entries.map((entry) => entry.toolId));
    const rest = supported.map(({ tool }) => tool).filter((tool) => !configuredIds.has(tool.id));
    const renamed = rest.flatMap((tool) => {
      const alias = twins.find(([, items]) =>
        items.some((entry) => entry.toolId === tool.id && keys.has(entry.server.address_key)))?.[0];
      return alias ? [{ tool, alias }] : [];
    });
    return {
      name,
      entries,
      address: [...new Set(entries.map((entry) => mcpServerAddress(entry.server)))].join(" · "),
      tools: supported.map(({ tool }) => tool).filter((tool) => configuredIds.has(tool.id)),
      sameAddress: twins.map(([other]) => other),
      renamed,
      unclear: rest.filter((tool) => unclearIds.has(tool.id) && !renamed.some((item) => item.tool.id === tool.id)),
    };
  }).sort((a, b) => a.name.localeCompare(b.name));

  return { services, unclear, supportedCount: supported.length };
}
