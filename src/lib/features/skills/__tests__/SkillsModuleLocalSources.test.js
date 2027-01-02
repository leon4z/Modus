// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const skillApiMocks = vi.hoisted(() => ({
  listGenericSkills: vi.fn(),
  listSkills: vi.fn(),
  previewDeleteFromTool: vi.fn(),
  executeDeleteFromTool: vi.fn(),
}));

const inventoryMocks = vi.hoisted(() => ({
  DEFAULT_SKILL_INVENTORY_TTL_MS: 60_000,
  getCachedSkillInventory: vi.fn(),
  getSkillInventory: vi.fn(),
  invalidateSkillInventory: vi.fn(),
}));

const toolStoreMocks = vi.hoisted(() => ({
  loadTools: vi.fn(),
}));

const settingsApiMocks = vi.hoisted(() => ({
  getSkillPerformanceDiagnosticsEnabled: vi.fn(),
}));

const loggingApiMocks = vi.hoisted(() => ({
  writeSkillPerformanceLog: vi.fn(),
  writeModulePerformanceLog: vi.fn(),
}));

vi.mock("$lib/features/skills/api/skills.js", () => skillApiMocks);
vi.mock("$lib/features/skills/queries/skillInventoryQuery.js", () => inventoryMocks);
vi.mock("$lib/features/settings/index.js", () => settingsApiMocks);
vi.mock("$lib/shared/logging/api.js", () => loggingApiMocks);
vi.mock("$lib/features/skills/components/SkillViewer.svelte", async () => {
  const mod = await import("../../../../test/stubs/SkillViewerStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/shared/components/ConfirmDialog.svelte", async () => {
  const mod = await import("../../../../test/stubs/ConfirmDialogStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/features/tools/index.js", async (importOriginal) => ({ ...await importOriginal(), loadTools: toolStoreMocks.loadTools }));
import SkillsModule from "$lib/features/skills/components/SkillsModule.svelte";
import { activeToolId, chosenMembers, managedToolIds, tools } from "$lib/features/tools/index.js";
import { setModulePerformanceDiagnosticsEnabledState } from "$lib/shared/diagnostics/modulePerformance.js";
import { locale } from "$lib/shared/i18n/index.js";

function createDeferred() {
  let resolve = () => {};
  let reject = () => {};
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

async function findCard(name) {
  return (await screen.findByRole("button", { name })).closest("li");
}

describe("SkillsModule local-source behavior", () => {
  beforeEach(() => {
    locale.set("en");
    tools.set([{ id: "codex", name: "Codex", detected: true }]);
    managedToolIds.set(["codex"]);
    activeToolId.set("codex");
    chosenMembers.set({});
    toolStoreMocks.loadTools.mockResolvedValue([]);
    settingsApiMocks.getSkillPerformanceDiagnosticsEnabled.mockResolvedValue(false);
    loggingApiMocks.writeSkillPerformanceLog.mockResolvedValue(undefined);
    loggingApiMocks.writeModulePerformanceLog.mockResolvedValue(undefined);
    setModulePerformanceDiagnosticsEnabledState(false);
    skillApiMocks.listGenericSkills.mockResolvedValue([]);
    skillApiMocks.listSkills.mockResolvedValue([]);
    inventoryMocks.getCachedSkillInventory.mockReturnValue(null);
    inventoryMocks.invalidateSkillInventory.mockImplementation(() => {});
    inventoryMocks.getSkillInventory.mockResolvedValue({
      skills: [
        {
          name: "demo-skill",
          display_name: "Demo Skill",
          description: "Demo description",
          path: "/skills/demo-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/demo-skill" },
          ],
        },
      ],
    });
  });

  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
    vi.useRealTimers();
  });

  it("shows one member at a time, with what all of them share", async () => {
    const member = (id, name) => ({ address: `openclaw:${id}`, id, name, is_default: id === "main", is_agent: false, linked: false,
      tool: { id: `openclaw:${id}`, name: `OpenClaw · ${name}`, detected: true } });
    tools.set([{ id: "openclaw", name: "OpenClaw", detected: true, members: [member("main", "main"), member("helper", "helper")] }]);
    managedToolIds.set(["openclaw"]);
    activeToolId.set("openclaw");
    const own = { openclaw: ["shared-one", "both"], "openclaw:main": ["both"], "openclaw:helper": ["helper-only"] };
    skillApiMocks.listSkills.mockImplementation(async (id) => own[id].map((name) => ({ name, display_name: name === "both" && id === "openclaw:main" ? "Zebra" : name, path: `/${id}/${name}`, tool_id: id })));
    const status = (id, name) => ({ toolId: id, status: "installed", path: `/${id}/${name}` });
    inventoryMocks.getSkillInventory.mockResolvedValue({ skills: [
      { name: "shared-one", toolStatuses: [status("openclaw", "shared-one")] },
      { name: "both", toolStatuses: [status("openclaw", "both")], memberStatuses: [status("openclaw:main", "both")] },
      { name: "helper-only", toolStatuses: [], memberStatuses: [status("openclaw:helper", "helper-only")] },
    ] });
    render(SkillsModule);
    // A Skill that only a member has can still be opened from the list of all Skills.
    expect(await screen.findByRole("button", { name: "helper-only" })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));
    // Its own copy wins over the one all members share, whatever they are called.
    expect((await findCard("Zebra")).textContent).toContain("OpenClaw · main");
    expect(screen.queryByRole("button", { name: "both" })).toBeNull();
    expect((await findCard("shared-one")).textContent).toContain("OpenClaw · All members");
    expect(screen.queryByRole("button", { name: "helper-only" })).toBeNull();

    await fireEvent.change(screen.getByRole("combobox", { name: "Choose a member" }), { target: { value: "openclaw:helper" } });
    expect((await findCard("helper-only")).textContent).toContain("OpenClaw · helper");
    expect((await findCard("both")).textContent).toContain("OpenClaw · All members");
  });

  it("adds the folder name when two skills show the same title", async () => {
    const skill = (name, display_name) => ({
      name, display_name, description: "", path: `/skills/${name}`,
      tool_statuses: [{ tool_id: "codex", status: "installed", path: `/codex/${name}` }],
    });
    inventoryMocks.getSkillInventory.mockResolvedValue({
      skills: [skill("computer-use", "orca-computer-use"), skill("orca-computer-use", "orca-computer-use"), skill("demo", "Demo Skill")],
    });
    render(SkillsModule);

    expect(await screen.findAllByText("orca-computer-use")).toHaveLength(2);
    expect(screen.getByText("Folder: computer-use · Codex")).toBeInTheDocument();
    expect(screen.queryAllByText(/^Folder:/)).toHaveLength(1);
  });

  it("renders only present tool icons in local, link, direct order", async () => {
    const local = { path: "/codex/demo", status: "variant_installed_copy", path_origin: "tool" };
    const direct = { path: "/shared/demo", status: "direct_read", path_origin: "generic" };
    inventoryMocks.getSkillInventory.mockResolvedValue({ skills: [{
      name: "demo", tool_statuses: [{ ...local, tool_id: "codex", sources: [direct, local] }],
    }] });
    skillApiMocks.listSkills.mockResolvedValue([{ name: "demo", tool_id: "codex", path: local.path }]);
    render(SkillsModule);
    await screen.findByRole("button", { name: /demo/ });
    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));
    await screen.findByRole("img", { name: "Installed separately · Reads shared folder" });
    const card = await findCard("demo");
    expect([...card.querySelectorAll("[data-mode]")].map(node => node.dataset.mode)).toEqual(["local", "direct"]);
  });

  it("shows shared usage as tool icons and sorts rows by their displayed name", async () => {
    const row = (name, display_name, tool_statuses) => ({
      name, display_name, tool_statuses,
      sharedSources: [{ path: "/shared/" + name, status: "installed", path_origin: "generic" }],
    });
    const direct = { tool_id: "codex", path: "/shared/a-dir", status: "direct_read", path_origin: "generic" };
    inventoryMocks.getSkillInventory.mockResolvedValue({ skills: [
      row("a-dir", "zebra", [{ ...direct, sources: [direct] }]),
      row("b-dir", "apple", []),
    ] });
    render(SkillsModule);
    await screen.findByRole("button", { name: /zebra/ });
    await fireEvent.click(screen.getByRole("button", { name: /^Shared/ }));
    const unused = await findCard("apple");
    const used = await findCard("zebra");
    expect(unused).toHaveTextContent("Unused");
    expect(used).not.toHaveTextContent("Unused");
    expect(unused.compareDocumentPosition(used)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(used.querySelector(".tool-icon-stack").getAttribute("aria-label")).toMatch(/^1 agents · 1 reading shared folder · 0 symlinked\n/);
  });

  it("says at the bottom of a card that its sources differ, next to the tool icons", async () => {
    const sources = ["one", "two"].map(name => ({
      path: "/" + name, status: "variant_installed_copy", path_origin: "tool", content_hash: name,
    }));
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({ skills: [{
      name: "compare-demo", description: "Full width description",
      tool_statuses: [{ ...sources[0], tool_id: "codex", sources }],
    }] });
    render(SkillsModule);
    const card = await findCard("compare-demo");
    expect(card).toHaveTextContent("Full width description");
    expect(card.querySelector(".foot")).toHaveTextContent("Different content");
    expect(card.querySelector(".tool-icon-stack").getAttribute("aria-label")).toMatch(/^2 sources · 1 agents\n/);
  });

  it("shows retained single-skill flow without update or batch entry points", async () => {
    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    });

    expect(screen.queryByRole("button", { name: "Batch" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check updates" })).not.toBeInTheDocument();
    expect(document.querySelector(".batch-action-bar")).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: /Demo Skill/ }));

    expect(screen.getByTestId("skill-viewer-stub")).toHaveTextContent("Viewing Demo Skill");
  });

  it("keeps performance diagnostics hidden during ordinary Skill usage", async () => {
    const { container } = render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    });

    expect(screen.queryByLabelText("Skill performance diagnostics")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Module performance diagnostics")).not.toBeInTheDocument();
    expect(loggingApiMocks.writeModulePerformanceLog).not.toHaveBeenCalled();
  });

  it("localizes the page title in Chinese", async () => {
    locale.set("zh");

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "技能" })).toBeInTheDocument();
    });
    expect(screen.queryByRole("heading", { name: "Skills" })).not.toBeInTheDocument();
  });

  it("shows opt-in performance diagnostics with request metrics", async () => {
    setModulePerformanceDiagnosticsEnabledState(true);

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    });

    const panel = await screen.findByLabelText("Module performance diagnostics");
    expect(panel).toHaveTextContent("Performance diagnostics");
    expect(panel).toHaveTextContent("Skills");
    expect(panel).toHaveTextContent("Requests:");
    expect(panel).not.toHaveTextContent("inventory");
    await waitFor(() => {
      expect(panel).toHaveTextContent("Requests: 2");
    });
    await fireEvent.click(screen.getByRole("button", { name: "Expand performance diagnostics" }));
    await waitFor(() => {
      expect(panel).toHaveTextContent("inventory");
      expect(panel).toHaveTextContent("tool-list");
    });
    await waitFor(() => {
      expect(loggingApiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "skills",
        reason: "entry",
        status: "success",
        requestCount: 2,
        requestCounts: expect.objectContaining({
          inventory: 1,
          "tool-list": 1,
        }),
      }));
    });
    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));
    await waitFor(() => {
      expect(panel).toHaveTextContent("Skills · Agents");
      expect(panel).not.toHaveTextContent("tool-list");
    });
    expect(skillApiMocks.listGenericSkills).not.toHaveBeenCalled();
  });

  it("derives the Shared tab from inventory without a separate shared scan", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "shared-skill",
          display_name: "Shared Skill",
          description: "Shared description",
          path: "/agents/skills/shared-skill",
          tool_statuses: [
            { tool_id: "codex", status: "variantInstalledCopy", path: "/agents/skills/shared-skill", path_origin: "generic" },
          ],
        },
        {
          name: "tool-only",
          display_name: "Tool Only",
          description: "Tool-only description",
          path: "/codex/tool-only",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/tool-only", path_origin: "tool" },
          ],
        },
      ],
    });

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Shared Skill/ })).toBeInTheDocument();
    });
    await fireEvent.click(screen.getByRole("button", { name: "Shared" }));

    expect(screen.getByRole("button", { name: /Shared Skill/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Tool Only/ })).not.toBeInTheDocument();
    expect(skillApiMocks.listGenericSkills).not.toHaveBeenCalled();
  });

  it("filters stale inventory snapshots to the current managed tools", async () => {
    tools.set([
      { id: "codex", name: "Codex", detected: true },
      { id: "cursor", name: "Cursor", detected: true },
    ]);
    managedToolIds.set(["cursor"]);
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "disabled-tool-only",
          display_name: "Disabled Tool Only",
          description: "Only present in the disabled tool snapshot",
          path: "/codex/disabled-tool-only",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/disabled-tool-only", path_origin: "tool" },
          ],
        },
        {
          name: "cursor-skill",
          display_name: "Cursor Skill",
          description: "Still managed",
          path: "/cursor/cursor-skill",
          tool_statuses: [
            { tool_id: "cursor", status: "installed", path: "/cursor/cursor-skill", path_origin: "tool" },
          ],
        },
      ],
    });

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Cursor Skill/ })).toBeInTheDocument();
    });
    expect(screen.queryByRole("button", { name: /Disabled Tool Only/ })).not.toBeInTheDocument();
    expect(await findCard(/Cursor Skill/)).toHaveTextContent("Cursor");
    expect(await findCard(/Cursor Skill/)).not.toHaveTextContent("Codex");
  });

  it("uses the current managed source path for same-name stale inventory entries", async () => {
    tools.set([
      { id: "codex", name: "Codex", detected: true },
      { id: "cursor", name: "Cursor", detected: true },
    ]);
    managedToolIds.set(["cursor"]);
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "same-name-skill",
          display_name: "Same Name Skill",
          description: "Same name across disabled and managed tools",
          path: "/codex/same-name-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/same-name-skill", path_origin: "tool" },
            { tool_id: "cursor", status: "installed", path: "/cursor/same-name-skill", path_origin: "tool" },
          ],
        },
      ],
    });

    render(SkillsModule);

    const card = await findCard(/Same Name Skill/);
    expect(card.querySelector('[role="tooltip"]')).toHaveTextContent("1 source");
    expect(card).not.toHaveTextContent("Codex");

    await fireEvent.click(card);

    expect(await screen.findByTestId("skill-viewer-stub")).toHaveAttribute("data-skill-path", "/cursor/same-name-skill");
  });

  it("filters visible Skill cards from the page-header search", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "alpha-skill",
          display_name: "Alpha Skill",
          description: "Matches the card list",
          path: "/skills/alpha-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/alpha-skill" },
          ],
        },
        {
          name: "beta-skill",
          display_name: "Beta Skill",
          description: "Different card",
          path: "/skills/beta-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/beta-skill" },
          ],
        },
      ],
    });

    const { container } = render(SkillsModule);

    expect(await screen.findByRole("button", { name: /Alpha Skill/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Beta Skill/ })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Search" }));
    await fireEvent.input(screen.getByPlaceholderText("Search visible Skills"), { target: { value: "alpha" } });
    expect(screen.queryByRole("region", { name: "Module search results" })).not.toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Alpha Skill/ })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /Beta Skill/ })).not.toBeInTheDocument();
    });

    await fireEvent.input(screen.getByPlaceholderText("Search visible Skills"), { target: { value: "" } });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Beta Skill/ })).toBeInTheDocument();
    });
  });

  it("names the active filter and marks only the current choice", async () => {
    render(SkillsModule);
    await screen.findByText("Demo Skill");
    await fireEvent.click(screen.getByRole("button", { name: "Filter" }));
    expect(screen.getByRole("button", { name: "All", pressed: true })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Agent only", pressed: false }));

    const active = screen.getByRole("button", { name: "Filter: Agent only" });
    expect(active).toHaveTextContent("");
    await fireEvent.click(active);
    expect(screen.getAllByRole("button", { pressed: true }).map((item) => item.textContent.trim())).toEqual(["Agent only"]);
    await fireEvent.click(screen.getByRole("button", { name: "All", pressed: false }));
    expect(screen.getByRole("button", { name: "Filter" })).toBeInTheDocument();
  });

  it("keeps the current list visible when a manual refresh fails", async () => {
    const rendered = render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    });

    inventoryMocks.getCachedSkillInventory.mockReturnValue(null);
    inventoryMocks.getSkillInventory.mockRejectedValueOnce(new Error("refresh failed"));

    await rendered.component.reload();

    expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    expect(screen.getByText(/Failed to load Skills/)).toBeInTheDocument();
  });

  it("does not claim the list is empty when loading failed", async () => {
    inventoryMocks.getCachedSkillInventory.mockReturnValue(null);
    inventoryMocks.getSkillInventory.mockRejectedValue(new Error("scan failed"));
    render(SkillsModule);
    expect(await screen.findByText(/Failed to load Skills/)).toBeInTheDocument();
    expect(document.querySelector(".empty")).toBeNull();
  });

  it("applies a detail Skill change locally before background inventory reconciliation", async () => {
    vi.useFakeTimers();
    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Demo Skill/ })).toBeInTheDocument();
    });
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole("button", { name: /Demo Skill/ }));
    await fireEvent.click(screen.getByTestId("skill-viewer-stub-change"));
    await tick();

    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(749);
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(1);
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(2);
    expect(inventoryMocks.getSkillInventory).toHaveBeenLastCalledWith({ force: true });
  });

  it("refreshes the visible inventory on focus only when the snapshot is stale", async () => {
    vi.useFakeTimers();
    const cached = { skills: [] };
    inventoryMocks.getCachedSkillInventory.mockReturnValue(cached);
    const { component } = render(SkillsModule);
    await tick();
    await component.refreshIfStale();
    expect(inventoryMocks.getSkillInventory).not.toHaveBeenCalled();
    inventoryMocks.getCachedSkillInventory.mockImplementation(options => options?.ttl ? null : cached);
    inventoryMocks.getSkillInventory.mockResolvedValue(cached);
    await component.refreshIfStale();
    await vi.advanceTimersByTimeAsync(301);
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);
  });

  it("renders an expired inventory snapshot immediately while refreshing inventory in the background", async () => {
    vi.useFakeTimers();
    setModulePerformanceDiagnosticsEnabledState(true);
    const staleInventory = {
      skills: [
        {
          name: "stale-skill",
          display_name: "Stale Skill",
          description: "From expired snapshot",
          path: "/skills/stale-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/stale-skill" },
          ],
        },
      ],
    };
    const freshInventory = {
      skills: [
        {
          name: "fresh-skill",
          display_name: "Fresh Skill",
          description: "From background refresh",
          path: "/skills/fresh-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/fresh-skill" },
          ],
        },
      ],
    };
    const refresh = createDeferred();
    inventoryMocks.getCachedSkillInventory.mockImplementation((options = {}) => (
      options.ttl === inventoryMocks.DEFAULT_SKILL_INVENTORY_TTL_MS ? null : staleInventory
    ));
    inventoryMocks.getSkillInventory.mockReturnValueOnce(refresh.promise);

    render(SkillsModule);

    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    await tick();

    expect(screen.getByRole("button", { name: /Stale Skill/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Fresh Skill/ })).not.toBeInTheDocument();
    expect(inventoryMocks.getSkillInventory).not.toHaveBeenCalled();
    expect(skillApiMocks.listSkills).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(300);
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);

    refresh.resolve(freshInventory);

    await Promise.resolve();
    await Promise.resolve();
    await tick();

    expect(screen.getByRole("button", { name: /Fresh Skill/ })).toBeInTheDocument();
    await vi.waitFor(() => {
      expect(loggingApiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "skills",
        reason: "entry",
        status: "success",
        requestCounts: expect.objectContaining({
          inventory: 1,
          "tool-list": 1,
        }),
        milestones: expect.arrayContaining([
          expect.objectContaining({ name: "inventory-stale-cache-ready" }),
          expect.objectContaining({ name: "visible-lists-ready" }),
          expect.objectContaining({ name: "background-refresh-scheduled" }),
          expect.objectContaining({ name: "inventory-ready" }),
        ]),
      }));
    });
  });

  it("does not let an expired-snapshot background refresh overwrite a later manual refresh", async () => {
    vi.useFakeTimers();
    const staleInventory = {
      skills: [
        {
          name: "stale-skill",
          display_name: "Stale Skill",
          description: "From expired snapshot",
          path: "/skills/stale-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/stale-skill" },
          ],
        },
      ],
    };
    const backgroundInventory = {
      skills: [
        {
          name: "background-skill",
          display_name: "Background Skill",
          description: "Older background result",
          path: "/skills/background-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/background-skill" },
          ],
        },
      ],
    };
    const manualInventory = {
      skills: [
        {
          name: "manual-skill",
          display_name: "Manual Skill",
          description: "Newer manual result",
          path: "/skills/manual-skill",
          tool_statuses: [
            { tool_id: "codex", status: "installed", path: "/codex/manual-skill" },
          ],
        },
      ],
    };
    const backgroundRefresh = createDeferred();
    const manualRefresh = createDeferred();
    inventoryMocks.getCachedSkillInventory.mockImplementation((options = {}) => (
      options.ttl === inventoryMocks.DEFAULT_SKILL_INVENTORY_TTL_MS ? null : staleInventory
    ));
    inventoryMocks.getSkillInventory
      .mockReturnValueOnce(backgroundRefresh.promise)
      .mockReturnValueOnce(manualRefresh.promise);

    const rendered = render(SkillsModule);

    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    await tick();

    expect(screen.getByRole("button", { name: /Stale Skill/ })).toBeInTheDocument();

    await vi.advanceTimersByTimeAsync(300);
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(1);

    const manualReload = rendered.component.reload();
    await Promise.resolve();
    expect(inventoryMocks.getSkillInventory).toHaveBeenCalledTimes(2);

    manualRefresh.resolve(manualInventory);
    await manualReload;
    await tick();

    expect(screen.getByRole("button", { name: /Manual Skill/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Background Skill/ })).not.toBeInTheDocument();

    backgroundRefresh.resolve(backgroundInventory);
    await Promise.resolve();
    await Promise.resolve();
    await tick();

    expect(screen.getByRole("button", { name: /Manual Skill/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Background Skill/ })).not.toBeInTheDocument();
  });

  it("does not show a new-source reminder for local shared or tool-directory sources", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "local-tool-skill",
          display_name: "Local Tool Skill",
          description: "Plain local source",
          path: "/tools/codex/skills/local-tool-skill",
          tool_statuses: [
            {
              tool_id: "codex",
              status: "localOnly",
              path: "/tools/codex/skills/local-tool-skill",
              path_origin: "tool",
            },
          ],
        },
      ],
    });

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Local Tool Skill/ })).toBeInTheDocument();
    });

    expect(screen.queryByRole("region", { name: /new skill source reminder/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: /new skill sources/i })).not.toBeInTheDocument();
  });

  it("surfaces metadata-backed Skill drift as a warning", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "drifted-skill",
          display_name: "Drifted Skill",
          description: "Metadata mismatch",
          path: "/tools/codex/skills/drifted-skill",
          tool_statuses: [
            {
              tool_id: "codex",
              tool_name: "Codex",
              status: "variant_drifted",
              path: "/tools/codex/skills/drifted-skill",
              path_origin: "tool",
            },
          ],
        },
      ],
    });
    skillApiMocks.listSkills.mockResolvedValue([
      {
        name: "drifted-skill",
        display_name: "Drifted Skill",
        description: "Metadata mismatch",
        path: "/tools/codex/skills/drifted-skill",
        tool_id: "codex",
      },
    ]);

    render(SkillsModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Drifted Skill/ })).toBeInTheDocument();
    });
    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Drifted Skill/ })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", {
      name: "This agent's skill content and metadata are inconsistent. Click for details.",
    })).toBeInTheDocument();
  });

  it("keeps a broken tool link visible in the tool list with an abnormal warning", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "broken-skill",
          display_name: "Broken Skill",
          description: "",
          path: "/tools/codex/skills/broken-skill",
          tool_statuses: [
            {
              tool_id: "codex",
              tool_name: "Codex",
              status: "broken_symlink",
              path: "/tools/codex/skills/broken-skill",
              path_origin: "tool",
              symlink_target: "/shared/missing-broken-skill",
            },
          ],
        },
      ],
    });
    skillApiMocks.listSkills.mockResolvedValue([
      {
        name: "broken-skill",
        display_name: "broken-skill",
        description: "",
        path: "/tools/codex/skills/broken-skill",
        tool_id: "codex",
        broken_symlink: true,
      },
    ]);

    render(SkillsModule);
    expect(await screen.findByRole("button", { name: /Broken Skill|broken-skill/i })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Shared" }));
    expect(screen.queryByRole("button", { name: /Broken Skill|broken-skill/i })).not.toBeInTheDocument();
    expect(screen.getByText("No shared Skills")).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));

    expect(await screen.findByRole("button", { name: /Broken Skill|broken-skill/i })).toBeInTheDocument();
    expect(screen.getByRole("button", {
      name: "This agent's symlink for this skill is broken. Click for details.",
    })).toBeInTheDocument();
    expect(screen.queryByText("Shared Directory")).not.toBeInTheDocument();
  });

  it("keeps client labels off tool cards even when two Antigravity roots contain the same skill", async () => {
    const id = "antigravity-2";
    const all = "/home/.gemini/config/skills";
    const cli = "/home/.gemini/antigravity-cli/skills";
    tools.set([{ id, name: "Antigravity", detected: true, capabilities: [
      { kind: "skill", format: "skill_directory", id: "skills", source_path: all },
      { kind: "skill", format: "skill_directory", id: "cli-skills", source_path: cli },
    ] }]);
    managedToolIds.set([id]);
    const shared = { name: "helper", path: all + "/helper", tool_id: id };
    inventoryMocks.getSkillInventory.mockResolvedValue({ skills: [] });
    skillApiMocks.listSkills.mockResolvedValue([
      shared, { ...shared, path: cli + "/helper" }, { name: "shell", path: cli + "/shell", tool_id: id },
      { name: "generic", path: "/home/.agents/skills/generic", tool_id: "generic" },
    ]);
    render(SkillsModule);
    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));
    expect(await screen.findAllByRole("button", { name: "helper" })).toHaveLength(1);
    expect(screen.getByRole("button", { name: "shell" })).toBeVisible();
    expect(await findCard("generic")).toHaveTextContent("Shared");
  });

  it("collapses duplicate tool entries and surfaces same-name source warnings", async () => {
    inventoryMocks.getSkillInventory.mockResolvedValueOnce({
      skills: [
        {
          name: "executing-plans",
          display_name: "Executing Plans",
          description: "Duplicate source demo",
          path: "/tools/codex/skills/executing-plans",
          tool_statuses: [
            {
              tool_id: "codex",
              tool_name: "Codex",
              status: "installed",
              path: "/tools/codex/skills/executing-plans",
              path_origin: "tool",
              abnormal_state: "duplicate_sources",
              sources: [
                {
                  tool_id: "codex",
                  tool_name: "Codex",
                  status: "installed",
                  path: "/tools/codex/skills/executing-plans",
                  path_origin: "tool",
                },
                {
                  tool_id: "codex",
                  tool_name: "Codex",
                  status: "installed",
                  path: "/tools/codex/skills/superpowers/skills/executing-plans",
                  path_origin: "tool",
                },
              ],
            },
          ],
        },
      ],
    });
    skillApiMocks.listSkills.mockResolvedValue([
      {
        name: "executing-plans",
        display_name: "Executing Plans",
        description: "first",
        path: "/tools/codex/skills/executing-plans",
        tool_id: "codex",
      },
      {
        name: "executing-plans",
        display_name: "Executing Plans",
        description: "second",
        path: "/tools/codex/skills/superpowers/skills/executing-plans",
        tool_id: "codex",
      },
    ]);

    render(SkillsModule);

    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));

    await waitFor(() => {
      expect(screen.getAllByRole("button", { name: /Executing Plans/ })).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getByRole("button", {
        name: "Multiple same-name sources exist under this agent. Click for details.",
      })).toBeInTheDocument();
    });
  });
});
