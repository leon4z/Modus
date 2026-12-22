import { describe, expect, it } from "vitest";
import { buildMcpOverview, mcpServerAddress } from "$lib/features/mcp/domain/mcpOverview.js";

const tool = (/** @type {string} */ id) => ({ id, name: id.toUpperCase(), capabilities: [] });
const source = (/** @type {any[]} */ servers, overrides = {}) => ({
  id: "mcp", label: "MCP", path: "/test/mcp.json", state: servers.length ? "loaded" : "empty", exists: true, servers, ...overrides,
});
const http = (/** @type {string} */ name, /** @type {string} */ url, /** @type {string} */ key) => ({ name, server_type: "http", url, address_key: key });

describe("MCP overview", () => {
  it("lists tools with and without a service and keeps differently named twins apart", () => {
    const { services } = buildMcpOverview([
      { tool: tool("a"), sources: [source([http("kb", "https://kb.test/mcp", "k1")])] },
      { tool: tool("b"), sources: [source([http("notes", "https://kb.test/mcp", "k1")])] },
      { tool: tool("c"), sources: [source([])] },
      { tool: tool("d"), sources: [source([], { state: "missing", exists: false })] },
    ]);
    expect(services.map((item) => item.name)).toEqual(["kb", "notes"]);
    const kb = services[0];
    expect(kb.sameAddress).toEqual(["notes"]);
    expect(kb.tools.map((item) => item.id)).toEqual(["a"]);
    expect(kb.missing.map((item) => [item.tool.id, item.alias])).toEqual([["b", "notes"], ["c", ""], ["d", ""]]);
  });

  it("does not link services that only share a host", () => {
    const { services } = buildMcpOverview([
      { tool: tool("a"), sources: [source([http("one", "https://host.test", "k1"), http("two", "https://host.test", "k2")])] },
    ]);
    expect(services.map((item) => item.sameAddress)).toEqual([[], []]);
  });

  it("reports unread configuration as unclear, never as not configured", () => {
    const { services, unclear } = buildMcpOverview([
      { tool: tool("a"), sources: [source([http("kb", "https://kb.test", "k1")])] },
      { tool: tool("broken"), sources: [source([], { state: "malformed" })] },
      { tool: tool("partial"), sources: [source([http("other", "https://o.test", "k2")], { has_warnings: true })] },
      { tool: tool("failed"), sources: [], failed: true },
    ]);
    const kb = /** @type {any} */ (services.find((item) => item.name === "kb"));
    expect(kb.missing).toEqual([]);
    expect(kb.unclear.map((/** @type {any} */ item) => item.id)).toEqual(["broken", "partial", "failed"]);
    expect(unclear).toHaveLength(3);
  });

  it("leaves out tools whose MCP support is absent or unconfirmed", () => {
    const { services, supportedCount } = buildMcpOverview([
      { tool: tool("a"), sources: [source([http("kb", "https://kb.test", "k1")])] },
      { tool: tool("none"), sources: [source([], { state: "unsupported" })] },
      { tool: tool("maybe"), sources: [source([], { state: "unknown" })] },
      { tool: tool("gone"), sources: [] },
    ]);
    expect(supportedCount).toBe(1);
    expect(services[0].missing).toEqual([]);
  });

  it("shows only the host or program of a service", () => {
    expect(mcpServerAddress({ url: "https://user:pw@kb.test/secret?token=x" })).toBe("https://kb.test");
    expect(mcpServerAddress({ command: "/opt/bin/node", args: ["--token=x"] })).toBe("node");
    expect(mcpServerAddress({ command: "run --token=x" })).toBe("stdio");
  });
});
