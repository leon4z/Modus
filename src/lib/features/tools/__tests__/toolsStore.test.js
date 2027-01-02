import { get } from "svelte/store";
import { beforeEach, describe, expect, it, vi } from "vitest";

const toolsApiMocks = vi.hoisted(() => ({
  listTools: vi.fn(),
}));

vi.mock("$lib/features/tools/api/tools.js", () => toolsApiMocks);

import { activeToolId, loadTools, shownMember, tools, withMembers } from "$lib/features/tools/stores/tools.js";

describe("tools store", () => {
  beforeEach(() => {
    tools.set([]);
    activeToolId.set(null);
    vi.clearAllMocks();
  });

  it("preserves the selected detected tool when tools refresh", async () => {
    activeToolId.set("dev-tool3");
    toolsApiMocks.listTools.mockResolvedValue([
      { id: "dev-tool1", detected: true },
      { id: "dev-tool3", detected: true },
    ]);

    await loadTools();

    expect(get(activeToolId)).toBe("dev-tool3");
  });

  it("falls back to the first detected tool when the previous selection is gone", async () => {
    activeToolId.set("missing-tool");
    toolsApiMocks.listTools.mockResolvedValue([
      { id: "dev-tool3", name: "Zed", detected: true },
      { id: "dev-tool1", name: "Codex", detected: true },
    ]);

    await loadTools();

    expect(get(activeToolId)).toBe("dev-tool1");
  });

  it("stores tools in alphabetic display order", async () => {
    toolsApiMocks.listTools.mockResolvedValue([
      { id: "zed", name: "Zed", detected: true },
      { id: "codex", name: "Codex", detected: true },
      { id: "claude-code", name: "Claude Code", detected: true },
    ]);

    await loadTools();

    expect(get(tools).map((tool) => tool.id)).toEqual(["claude-code", "codex", "zed"]);
  });

  it("lists the members of an agent after it and says what the agent itself stands for", () => {
    const hermes = { id: "hermes-agent", name: "Hermes Agent", detected: true, members: [
      { address: "hermes-agent", name: "default", is_default: true, is_agent: true, tool: null },
      { address: "hermes-agent:coder", name: "coder", is_agent: false, linked: true, tool: { id: "hermes-agent:coder", name: "Hermes Agent · coder", detected: true } },
    ] };
    const claw = { id: "openclaw", name: "OpenClaw", detected: true, members: [
      { address: "openclaw:main", name: "main", is_agent: false, tool: { id: "openclaw:main", name: "OpenClaw · main", detected: true } },
    ] };
    const rows = withMembers([{ id: "codex", name: "Codex", detected: true }, hermes, claw], (key) => key);
    expect(rows.map((row) => [row.id, row.agentId, row.name])).toEqual([
      ["codex", "codex", "Codex"],
      ["hermes-agent", "hermes-agent", "Hermes Agent · tools.member.default"],
      ["hermes-agent:coder", "hermes-agent", "Hermes Agent · coder"],
      ["openclaw", "openclaw", "OpenClaw · tools.member.all"],
      ["openclaw:main", "openclaw", "OpenClaw · main"],
    ]);
    expect(rows[2].linked).toBe(true);
    expect(shownMember(hermes, {})).toBe("hermes-agent");
    expect(shownMember(hermes, { "hermes-agent": "hermes-agent:coder" })).toBe("hermes-agent:coder");
    // The chosen one is gone.
    expect(shownMember(claw, { openclaw: "openclaw:old" })).toBe("openclaw:main");
  });
});
