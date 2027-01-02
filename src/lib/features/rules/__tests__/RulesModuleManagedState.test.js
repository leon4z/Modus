// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/index.js";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

async function replaceSourceEditorText(user, text) {
  const editor = screen.getByRole("textbox");
  await user.click(editor);
  await user.keyboard("{Control>}a{/Control}");
  await user.paste(text);
  return editor;
}

const rulesApiMocks = vi.hoisted(() => ({
  previewRuleChange: vi.fn(),
  createRuleFile: vi.fn(),
  createRuleDirectory: vi.fn(),
  deleteRuleEntry: vi.fn(),
  diffRules: vi.fn(),
  getDefaultRuleInjectionBaselines: vi.fn(),
  getManagedRulesState: vi.fn(),
  injectDefaultRules: vi.fn(),
  leaveRuleManagementTargets: vi.fn(),
  adoptRuleManagementTargets: vi.fn(),
  listDefaultRules: vi.fn(),
  readRuleContent: vi.fn(),
  renameRuleEntry: vi.fn(),
  saveDefaultRule: vi.fn(),
  setDefaultRuleInjectionBaselines: vi.fn(),
  syncManagedRuleTargets: vi.fn(),
  writeRule: vi.fn(),
}));
const loggerMocks = vi.hoisted(() => ({
  logAppEvent: vi.fn(),
}));
const toolStoreMocks = vi.hoisted(() => ({
  loadTools: vi.fn(),
}));
const toolApiMocks = vi.hoisted(() => ({
  getInjectionTargets: vi.fn(),
  setInjectionTarget: vi.fn(),
}));
vi.mock("$lib/features/rules/api/rules.js", () => rulesApiMocks);
vi.mock("$lib/shared/logging/appLogger.js", () => loggerMocks);
vi.mock("$lib/features/tools/api/tools.js", () => toolApiMocks);
vi.mock("$lib/features/tools/index.js", async (importOriginal) => {
  const { derived, writable } = await import("svelte/store");
  const toolFeature = await importOriginal();
  const activeToolId = writable("codex");
  const activeRulesTab = writable("global");
  const pendingSubTab = writable(null);
  const managedToolIds = writable([]);
  const rawTools = writable([]);
  function setToolsAndDefaultManaged(value) {
    const next = Array.isArray(value) ? value : [];
    rawTools.set(next);
    managedToolIds.set(next.filter((tool) => tool.detected).map((tool) => tool.id));
  }
  const tools = {
    subscribe: rawTools.subscribe,
    set: setToolsAndDefaultManaged,
    update(updater) {
      rawTools.update((current) => {
        const next = updater(current);
        managedToolIds.set((Array.isArray(next) ? next : []).filter((tool) => tool.detected).map((tool) => tool.id));
        return next;
      });
    },
  };
  const detectedTools = derived(rawTools, ($tools) => $tools.filter((tool) => tool.detected));
  const managedTools = derived(
    [detectedTools, managedToolIds],
    ([$detected, $managed]) => $detected.filter((tool) => $managed.includes(tool.id)),
  );
  const activeTool = derived(
    [tools, activeToolId],
    ([$tools, $activeToolId]) => $tools.find((tool) => tool.id === $activeToolId) || null,
  );
  return {
    ...toolFeature,
    tools,
    activeTool,
    activeToolId,
    activeRulesTab,
    pendingSubTab,
    managedToolIds,
    managedTools,
    detectedTools,
    loadTools: toolStoreMocks.loadTools,
    getInjectionTargets: toolApiMocks.getInjectionTargets,
    setInjectionTarget: toolApiMocks.setInjectionTarget,
    getToolName(toolId, toolsList = []) {
      return toolsList.find((tool) => tool.id === toolId)?.name || toolId;
    },
  };
});
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import { setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
import RulesModule from "$lib/features/rules/components/RulesModule.svelte";
import { defaultRuleFingerprint, scopedDefaultRuleFingerprint } from "$lib/features/rules/domain/ruleInjectionState.js";
import {
  modulePerformanceSummaries,
  setModulePerformanceDiagnosticsEnabledState,
} from "$lib/shared/diagnostics/modulePerformance.js";
import { locale } from "$lib/shared/i18n/index.js";
import * as toolStores from "$lib/features/tools/index.js";

const driftState = {
  rule_sets: [
    {
      rule_id: "common_rule",
      rule_name: "Global Rules",
      managed_tool_ids: ["codex"],
      source_pending: false,
    },
  ],
  targets: [
    {
      tool_id: "codex",
      tool_name: "Codex",
      target_path: "/codex/AGENTS.md",
      rule_set_ids: ["common_rule"],
      rule_set_names: ["Global Rules"],
      classification: "drifted", issue: "change",
      reason: "managed_block_drift",
      can_read: true,
      can_write: true,
      source_pending: false,
      has_managed_block: true,
      expected_block: "expected",
      current_block: "current",
    },
  ],
  summary: {
    managed_rule_sets: 1,
    managed_targets: 1,
    in_sync_targets: 0,
    requires_sync_targets: 0,
    drifted_targets: 1,
    unresolved_targets: 0,
    pending_source_rule_sets: 0,
    affected_tool_ids: ["codex"],
  },
};

const cleanState = {
  ...driftState,
  targets: [{ ...driftState.targets[0], classification: "in_sync", issue: undefined, reason: "in_sync", current_block: "expected" }],
  summary: {
    ...driftState.summary,
    in_sync_targets: 1,
    drifted_targets: 0,
    affected_tool_ids: [],
  },
};

function installLocalStorageStub(seed = {}) {
  const storage = new Map(Object.entries(seed));
  vi.stubGlobal("localStorage", {
    getItem: vi.fn((key) => storage.has(key) ? storage.get(key) : null),
    setItem: vi.fn((key, value) => storage.set(key, String(value))),
  });
  return storage;
}

describe("RulesModule managed state", () => {
  let defaultRulesState;
  let baselineState;
  let managedRulesStateResponse;

  beforeEach(() => {
    rulesApiMocks.previewRuleChange.mockImplementation(async (id, path) => ({ revision: "rev", path, tools: [id], identity: "file-id", warnings: [] }));
    rulesApiMocks.readRuleContent.mockReset().mockImplementation(async (path) => {
      const sources = get(toolStores.tools).flatMap((tool) => tool.rule_sources || []);
      return { content: sources.find((source) => source.path === path)?.content || "", identity: "file-id" };
    });
    installLocalStorageStub({
      "modus.rules.toolFileNavigation.collapsed": "false",
    });
    setModulePerformanceDiagnosticsEnabledState(false);
    locale.set("en");
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    toolStores.activeToolId.set("codex");
    toolStores.activeRulesTab.set("global");
    defaultRulesState = [
      {
        id: "common_rule",
        name: "Global Rules",
        content: "expected",
        inject_to: [],
        managed_targets: ["codex"],
      },
    ];
    baselineState = {
      common_rule: "v1:current",
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    managedRulesStateResponse = driftState;
    rulesApiMocks.listDefaultRules.mockImplementation(() => Promise.resolve(defaultRulesState));
    rulesApiMocks.getDefaultRuleInjectionBaselines.mockImplementation(() => Promise.resolve(baselineState));
    rulesApiMocks.setDefaultRuleInjectionBaselines.mockImplementation((next) => {
      baselineState = next;
      return Promise.resolve(true);
    });
    rulesApiMocks.saveDefaultRule.mockImplementation((rule) => {
      defaultRulesState = defaultRulesState.map((item) => item.id === rule.id ? { ...item, ...rule } : item);
      return Promise.resolve(true);
    });
    rulesApiMocks.injectDefaultRules.mockResolvedValue(true);
    toolApiMocks.getInjectionTargets.mockResolvedValue({ codex: "/codex/AGENTS.md" });
    rulesApiMocks.getManagedRulesState.mockImplementation(() => Promise.resolve(managedRulesStateResponse));
    rulesApiMocks.diffRules.mockResolvedValue({
      left_label: "Rules in Codex file",
      right_label: "Rules in app",
      changes: [
        { tag: "equal", content: "unchanged before 1" },
        { tag: "equal", content: "unchanged before 2" },
        { tag: "equal", content: "unchanged before 3" },
        { tag: "delete", content: "current" },
        { tag: "insert", content: "expected" },
        { tag: "equal", content: "unchanged after 1" },
        { tag: "equal", content: "unchanged after 2" },
        { tag: "equal", content: "unchanged after 3" },
      ],
    });
    rulesApiMocks.syncManagedRuleTargets.mockImplementation(() => {
      managedRulesStateResponse = cleanState;
      return Promise.resolve({
        requested_tool_ids: ["codex"],
        succeeded_tool_ids: ["codex"],
        failed: [],
        state: cleanState,
      });
    });
    rulesApiMocks.leaveRuleManagementTargets.mockImplementation(() => {
      const state = { ...cleanState, rule_sets: [{ ...cleanState.rule_sets[0], managed_tool_ids: [] }], targets: [] };
      managedRulesStateResponse = state;
      return Promise.resolve({
        requested_tool_ids: ["codex"],
        succeeded_tool_ids: ["codex"],
        failed: [],
        state,
      });
    });
    rulesApiMocks.writeRule.mockResolvedValue("file-id");
    rulesApiMocks.createRuleFile.mockResolvedValue("file-id");
    rulesApiMocks.createRuleDirectory.mockResolvedValue(undefined);
    rulesApiMocks.deleteRuleEntry.mockResolvedValue({ deletes: [], changes: [] });
    rulesApiMocks.renameRuleEntry.mockResolvedValue("/codex/rules/renamed.md");
    toolStoreMocks.loadTools.mockResolvedValue(undefined);
    toolApiMocks.setInjectionTarget.mockResolvedValue(true);
    loggerMocks.logAppEvent.mockResolvedValue(undefined);
  });

  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("shows all rule files together without client filters or loading predictions", async () => {
    const user = userEvent.setup();
    const path = "/home/.cursor/rules/team/deep.mdc";
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("cursor");
    toolStores.tools.set([{ id: "cursor", name: "Grok Build", detected: true,
      rule_sources: [
        { label: "deep.mdc", path, content: "original" },
        { label: "other.md", path: "/home/.grok/rules/other.md", content: "other" },
      ] }]);
    render(RulesModule);
    expect(await screen.findByRole("button", { name: "deep.mdc" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "other.md" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit" }));
    expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
    expect(screen.queryByText("Scope and evidence")).not.toBeInTheDocument();
    await replaceSourceEditorText(user, "draft");
    expect(rulesApiMocks.previewRuleChange).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("cursor", path, "draft", "original", "rev"));
    expect(rulesApiMocks.previewRuleChange).toHaveBeenCalledTimes(1);
  });

  it("requires explicit selection and injects a shared file only once", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = { ...driftState,
      targets: [...driftState.targets, { ...driftState.targets[0], tool_id: "other", tool_name: "Other" }],
      summary: { ...driftState.summary, affected_tool_ids: ["codex","other"] } };
    toolStores.tools.set(["codex","other"].map(id => ({ id, name:id, detected:true, rule_sources:[] })));
    rulesApiMocks.previewRuleChange.mockResolvedValue({ revision: "shared-rev", tools:["codex","other"], warnings:["shared"] });
    render(RulesModule);
    await user.click(await screen.findByRole("button",{name:"Inject"}));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    const check = within(modal).getByRole("checkbox");
    expect(check).not.toBeChecked();
    const button = within(modal).getByRole("button",{name:"Inject"});
    expect(button).toBeDisabled();
    await user.click(check);
    expect(button).toHaveAccessibleName("Inject 2 agents");
    await user.click(button);
    await waitFor(() => expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledTimes(1));
    expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("codex","/codex/AGENTS.md","shared-rev");
  });

  it("does not acknowledge exceptions while there are unchecked changes", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = { ...driftState,
      targets: [...driftState.targets, { ...driftState.targets[0], tool_id: "other", tool_name: "Other", can_write: false, issue: "exception", reason: "read_only_target" }],
      summary: { ...driftState.summary, affected_tool_ids: ["codex","other"] } };
    toolStores.tools.set(["codex","other"].map(id => ({ id, name:id, detected:true, rule_sources:[] })));
    rulesApiMocks.previewRuleChange.mockResolvedValue({ revision: "rev", tools:["codex"], warnings:["drift"], expected_block:"new" });
    render(RulesModule);
    await user.click(await screen.findByRole("button",{name:"Inject"}));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(within(modal).getByText("Cannot inject 1 agent")).toBeInTheDocument();
    expect(within(modal).getByRole("button",{ name:"Inject" })).toBeDisabled();
    await user.click(within(modal).getByRole("checkbox"));
    await user.click(within(modal).getByRole("button",{ name:"View changes" }));
    await waitFor(() => expect(rulesApiMocks.diffRules).toHaveBeenLastCalledWith("", "Rules in codex file", "new", "Rules in app"));
    const collapse = await within(modal).findByRole("button",{ name:"Collapse" });
    expect(collapse).toHaveAttribute("aria-expanded","true");
    await user.click(collapse);
    expect(within(modal).getByRole("button",{ name:"View changes" })).toHaveAttribute("aria-expanded","false");
    expect(within(modal).getByRole("checkbox")).toBeChecked();
    expect(within(modal).getByRole("button",{ name:"Inject 1 agent" })).toBeEnabled();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("labels Grok sources by registered directory without repeating an injection file or filtering clients", async () => {
    const id = "cursor";
    const app = "/Users/visual/.cursor/rules";
    const cli = "/Users/visual/.grok/rules";
    const shared = { path: app + "/AGENTS.mdc", label: "AGENTS.mdc", content: "shared body" };
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([{
      id, name: "Grok Build", detected: true,
      capabilities: [
        { id: "cursor-user-rules", kind: "rule", format: "mdc", source_path: app },
        { id: "agents-rule", kind: "rule", format: "mdc", source_path: shared.path },
        { id: "grok-user-rules", kind: "rule", format: "directory", source_path: cli },
      ],
      rule_sources: [shared, { ...shared, label: "also registered" },
        { path: cli + "/script.md", label: "CLI · script.md", content: "cli body" }],
    }]);
    toolStores.activeToolId.set(id);
    const user = userEvent.setup();
    render(RulesModule);
    expect(await screen.findAllByRole("button", { name: /AGENTS.mdc APP \/ CLI/ })).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: /script.md CLI/ }));
    expect(await screen.findByText("cli body")).toBeVisible();
    expect(screen.getByText("~/.grok/rules/script.md")).toBeVisible();
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("uses identity paired with the opened content even after a stale tree scan", async () => {
    const user = userEvent.setup();
    const path = "/codex/AGENTS.md";
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([{id:"codex", name:"Codex", detected:true, rule_sources:[{path,label:"AGENTS.md",content:"old"}]}]);
    rulesApiMocks.readRuleContent.mockResolvedValue({ content:"fresh", identity:"new-id" });
    rulesApiMocks.previewRuleChange.mockResolvedValue({revision:"rev", path, tools:["codex"], identity:"new-id", warnings:[]});
    render(RulesModule);
    await screen.findByText("fresh");
    await user.click(screen.getByRole("button",{name:"Edit"}));
    await replaceSourceEditorText(user,"draft");
    await user.click(screen.getByRole("button",{name:"Save changes"}));
    await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("codex",path,"draft","fresh","rev"));
  });

  it("keeps the draft until a failed initial read has been compared with disk", async () => {
    const user = userEvent.setup();
    const path = "/codex/AGENTS.md";
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([{ id: "codex", name: "Codex", detected: true,
      rule_sources: [{ path, label: "AGENTS.md", content: "cached" }] }]);
    rulesApiMocks.readRuleContent.mockRejectedValueOnce("configuration_changed");
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "keep this");
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await user.click(await screen.findByRole("button", { name: "Compare with disk" }));
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
    await user.click(await screen.findByRole("button", { name: /Keep draft and use this version/ }));
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("codex", path, "keep this", "cached", "rev"));
  });

  it("uses the new file identity after save and rejects a replacement before the next save", async () => {
    const user = userEvent.setup();
    const path = "/codex/AGENTS.md";
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([{ id: "codex", name: "Codex", detected: true,
      rule_sources: [{ path, label: "AGENTS.md", content: "old" }] }]);
    rulesApiMocks.readRuleContent.mockResolvedValue({ content: "old", identity: "opened" });
    rulesApiMocks.writeRule.mockResolvedValueOnce("saved").mockResolvedValueOnce("saved-again");
    rulesApiMocks.previewRuleChange
      .mockResolvedValueOnce({ revision: "first", path, identity: "opened", warnings: [] })
      .mockResolvedValueOnce({ revision: "next", path, identity: "saved", warnings: [] })
      .mockResolvedValueOnce({ revision: "final", path, identity: "replaced", warnings: [] });
    render(RulesModule);
    for (const draft of ["first draft", "second draft", "third draft"]) {
      await user.click(await screen.findByRole("button", { name: "Edit" }));
      await replaceSourceEditorText(user, draft);
      await user.click(screen.getByRole("button", { name: "Save changes" }));
    }
    expect(await screen.findByRole("button", { name: "Compare with disk" })).toBeInTheDocument();
    expect(rulesApiMocks.writeRule).toHaveBeenCalledTimes(2);
    expect(rulesApiMocks.writeRule).toHaveBeenLastCalledWith("codex", path, "second draft", "first draft", "next");
    expect(screen.getByRole("textbox")).toBeInTheDocument();
  });

  it("keeps a draft when a change to a shared file is cancelled", async () => {
    const user = userEvent.setup();
    const path = "/codex/AGENTS.override.md";
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([{id:"codex",name:"Codex",detected:true,rule_sources:[{path,label:"AGENTS.override.md",content:"old"}]}]);
    rulesApiMocks.previewRuleChange.mockResolvedValue({revision:"rev",path,identity:"file-id",tools:["codex","claude-code"],warnings:["shared"]});
    render(RulesModule);
    await user.click(await screen.findByRole("button",{name:"Edit"}));
    await replaceSourceEditorText(user, " ");
    await user.click(screen.getByRole("button",{name:"Save changes"}));
    const confirm = await screen.findByRole("button",{name:"Confirm change"});
    expect(screen.getByText(/Linked agents.*codex, claude-code/)).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(confirm).not.toBeInTheDocument();
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
    expect(screen.getByRole("textbox")).toBeInTheDocument();
  });

  it("switches the Tool Rules tab away from a disabled active tool", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [{ label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Codex" }],
      },
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [{ label: "CURSOR.md", path: "/cursor/CURSOR.md", content: "# Cursor" }],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    toolStores.activeToolId.set("cursor");

    render(RulesModule);

    await waitFor(() => {
      expect(get(toolStores.activeToolId)).toBe("codex");
      expect(document.querySelector(".file-viewer-title")?.textContent).toBe("AGENTS.md");
    });
    expect(screen.queryByLabelText("Module performance diagnostics")).not.toBeInTheDocument();
    expect(get(modulePerformanceSummaries)).toEqual({});
  });

  it("shows an empty Tool Rules state when every detected tool is disabled", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [{ label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Codex" }],
      },
    ]);
    toolStores.managedToolIds.set([]);
    toolStores.activeToolId.set("codex");

    render(RulesModule);

    expect(await screen.findByText("No enabled agents")).toBeInTheDocument();
    expect(document.querySelector(".file-viewer-title")).toBeNull();
  });

  it("searches the current global rule content from the header search", async () => {
    defaultRulesState = [{
      ...defaultRulesState[0],
      content: "# Decision Boundary\n\nUse decisions carefully.",
    }];
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };

    const { container } = render(RulesModule, { searchOpen: true, globalSearchQuery: "decision" });

    expect(await screen.findByPlaceholderText("Search current content")).toBeInTheDocument();
    expect(container.querySelector(".view-fixed-header")).not.toHaveClass("view-fixed-header--search-popover");
    await waitFor(() => {
      expect(document.querySelector(".workspace-search-highlight--active")?.textContent?.toLowerCase()).toBe("decision");
    });
    expect(screen.queryByRole("region", { name: "Current file tree search results" })).not.toBeInTheDocument();
  });

  it("clears the header search when switching between Rules pages", async () => {
    const user = userEvent.setup();
    defaultRulesState = [{
      ...defaultRulesState[0],
      content: "# Decision Boundary\n\nUse decisions carefully.",
    }];

    render(RulesModule, { searchOpen: true, globalSearchQuery: "decision" });

    expect(await screen.findByPlaceholderText("Search current content")).toHaveValue("decision");
    await user.click(screen.getByRole("button", { name: "Agents" }));

    expect(screen.queryByPlaceholderText("Search current content")).not.toBeInTheDocument();
    expect(screen.queryByPlaceholderText("Search current file tree")).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue("decision")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Search" }));
    expect(await screen.findByPlaceholderText("Search current file tree")).toHaveValue("");
  });

  it("does not propose reinjection after saving a rule already present in all 11 files", async () => {
    const user = userEvent.setup();
    const tools = Array.from({ length: 11 }, (_, i) => ({
      id: `tool-${i}`, name: `Tool ${i}`, detected: true, rule_sources: [],
    }));
    toolStores.tools.set(tools);
    defaultRulesState = [{ id: "common_rule", name: "Global Rules", content: "previous", inject_to: [] }];
    baselineState.common_rule = defaultRuleFingerprint(defaultRulesState[0]);
    managedRulesStateResponse = {
      ...cleanState,
      targets: tools.map(({ id, name }) => ({
        ...cleanState.targets[0], tool_id: id, tool_name: name, target_path: `/${id}/AGENTS.md`,
        expected_block: "previous", current_block: "previous",
      })),
    };
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "already on disk");
    managedRulesStateResponse = {
      ...cleanState,
      targets: managedRulesStateResponse.targets.map(target => ({
        ...target, current_block: "already on disk", expected_block: "already on disk", source_pending: true,
      })),
      summary: { ...cleanState.summary, managed_targets: 11, in_sync_targets: 11 },
    };
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("button", { name: "View details" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
    expect(rulesApiMocks.setDefaultRuleInjectionBaselines).not.toHaveBeenCalled();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("counts only changed tools, opens the first diff and skips matching targets in the preview", async () => {
    const user = userEvent.setup();
    toolStores.tools.set(["codex", "other", "broken"].map(id => ({ id, name: id, detected: true, rule_sources: [] })));
    defaultRulesState[0].managed_targets = ["codex", "other", "broken"];
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        { ...cleanState.targets[0], tool_id: "other", tool_name: "Other", target_path: "/other/rules.md" },
        { ...driftState.targets[0], tool_id: "broken", tool_name: "Broken", target_path: "/broken/rules.md",
          classification: "unresolved", issue: "exception", reason: "unreadable_target", current_block: null, can_read: false },
        driftState.targets[0],
      ],
    };
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "View details" }));
    expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
    expect(screen.getByText("1 agent needs attention")).toBeInTheDocument();
    expect(screen.queryByText("/other/rules.md")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toHaveAttribute("aria-expanded", "true");
    expect((await screen.findByText("current")).closest(".diff-line")).toHaveClass("delete");
    expect(document.querySelector(".rule-issue-diff-lines .insert")).toHaveTextContent("expected");
    expect(rulesApiMocks.diffRules).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("button", { name: /Broken/ }));
    expect(screen.getByText("The target rule file cannot be read.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(within(modal).queryByText("/other/rules.md")).not.toBeInTheDocument();
    expect(within(modal).getByText("/broken/rules.md")).toBeInTheDocument();
    expect(rulesApiMocks.previewRuleChange).toHaveBeenCalledTimes(1);
    expect(rulesApiMocks.previewRuleChange).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "inject");
  });

  it("drops an update resolved on disk between the banner and preview", async () => {
    const user = userEvent.setup();
    render(RulesModule);
    const inject = await screen.findByRole("button", { name: "Inject" });
    managedRulesStateResponse = cleanState;
    await user.click(inject);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument());
    expect(screen.queryByText("Inject Rules")).not.toBeInTheDocument();
    expect(rulesApiMocks.previewRuleChange).not.toHaveBeenCalled();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("does not reuse stale paths if the scan before the preview fails", async () => {
    const user = userEvent.setup();
    render(RulesModule);
    const inject = await screen.findByRole("button", { name: "Inject" });
    rulesApiMocks.getManagedRulesState.mockRejectedValueOnce(new Error("scan unavailable"));
    await user.click(inject);
    expect(await screen.findByText(/scan unavailable/)).toBeInTheDocument();
    expect(screen.queryByText("Inject Rules")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
    expect(rulesApiMocks.previewRuleChange).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(await screen.findByRole("button", { name: "Inject" })).toBeEnabled();
    expect(screen.queryByText(/scan unavailable/)).not.toBeInTheDocument();
  });

  it("opens only the first diff and distinguishes comparison failures from no changes", async () => {
    const user = userEvent.setup();
    locale.set("zh");
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        driftState.targets[0],
        { ...driftState.targets[0], tool_id: "qoder", tool_name: "Qoder", target_path: "/qoder/AGENTS.md" },
      ],
    };
    rulesApiMocks.diffRules.mockRejectedValueOnce(new Error("diff error"));
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "查看详情" }));
    expect(screen.getByText("2 个智能体待更新")).toBeInTheDocument();
    expect(await screen.findByText("无法加载差异，请刷新后重试。")).toBeInTheDocument();
    expect(screen.queryByText("暂无可显示的差异")).not.toBeInTheDocument();
    expect(rulesApiMocks.diffRules).toHaveBeenCalledTimes(1);
    const other = screen.getByRole("button", { name: /Qoder.*待更新/ });
    expect(other).toHaveAttribute("aria-expanded", "false");
    await user.click(other);
    expect(await screen.findByText("current")).toBeInTheDocument();
    expect(rulesApiMocks.diffRules).toHaveBeenCalledTimes(2);
  });

  it("shows one update banner and opens an injection preview for writable targets", async () => {
    const user = userEvent.setup();
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    rulesApiMocks.injectDefaultRules.mockImplementation(() => {
      managedRulesStateResponse = cleanState;
      return Promise.resolve(true);
    });

    render(RulesModule);

    await waitFor(() => {
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
      expect(screen.queryByText("Managed block drifted")).not.toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toHaveAttribute("aria-expanded", "true");
    await waitFor(() => {
      expect(rulesApiMocks.diffRules).toHaveBeenCalledWith(
        "current",
        "Rules in Codex file",
        "expected",
        "Rules in app",
      );
      expect(screen.getAllByText("expected").length).toBeGreaterThan(0);
      expect(screen.getByText("current")).toBeInTheDocument();
      expect(screen.queryByText("Rules in app")).not.toBeInTheDocument();
      expect(screen.queryByText("Rules in Codex file")).not.toBeInTheDocument();
      expect(screen.queryByText("unchanged before 1")).not.toBeInTheDocument();
      expect(screen.getAllByText("…").length).toBeGreaterThan(0);
    });
    expect(screen.getByRole("button", { name: "Hide details" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Codex.*Needs update/ }));
    expect(screen.queryByText("current")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Hide details" }));
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.getByText("current")).toBeInTheDocument();
    expect(rulesApiMocks.diffRules).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modalTitle = await screen.findByText("Inject Rules");
    const modal = modalTitle.closest(".modal");
    await waitFor(() => {
      expect(within(modal).getByText("Update 1 file")).toBeInTheDocument();
      expect(within(modal).getByText("/codex/AGENTS.md")).toBeInTheDocument();
    });
    expect(within(modal).getByText("/codex/AGENTS.md")).not.toHaveAttribute("title");

    await user.click(within(modal).getByRole("button", { name: "Inject 1 agent" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "rev");
      expect(rulesApiMocks.syncManagedRuleTargets).not.toHaveBeenCalled();
      expect(screen.getByText("Injection complete: injected 1 agents")).toBeInTheDocument();
      expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
      expect(screen.queryByText("Needs update")).not.toBeInTheDocument();
    });
  });

  it("keeps pending global rule updates scoped to the rule targets", async () => {
    const user = userEvent.setup();
    baselineState = {
      common_rule: "outdated",
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/claude/CLAUDE.md",
            label: "CLAUDE.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["codex", "claude_code"]);

    render(RulesModule);

    expect(await screen.findByText("1 agent needs a rule update")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View details" }));

    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toBeInTheDocument();
    expect(screen.queryByText("Claude Code")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(within(modal).getByText("/codex/AGENTS.md")).toBeInTheDocument();
    expect(within(modal).queryByText("Claude Code")).not.toBeInTheDocument();
  });

  it("does not show pending global updates for disabled historical targets", async () => {
    managedRulesStateResponse = cleanState;
    defaultRulesState = [
      {
        ...defaultRulesState[0],
        managed_targets: ["codex", "disabled-tool"],
      },
    ];
    baselineState = {
      common_rule: scopedDefaultRuleFingerprint(defaultRulesState[0], ["codex"]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };

    render(RulesModule);

    expect(await screen.findByText("Global Rules")).toBeInTheDocument();
    await waitFor(() => {
      expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalled();
    });
    expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
  });

  it("does not show pending updates for an absent historically managed tool", async () => {
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
      { id: "hermes-agent", name: "Hermes Agent", detected: false, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["hermes-agent"]);
    defaultRulesState = [
      {
        ...defaultRulesState[0],
        managed_targets: ["hermes-agent"],
      },
    ];
    baselineState = {
      common_rule: "outdated",
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    managedRulesStateResponse = {
      ...cleanState,
      rule_sets: [
        {
          ...cleanState.rule_sets[0],
          managed_tool_ids: [],
          source_pending: false,
        },
      ],
      targets: [],
      summary: {
        ...cleanState.summary,
        managed_targets: 0,
        in_sync_targets: 0,
        affected_tool_ids: [],
      },
    };

    render(RulesModule);

    expect(await screen.findByText("Global Rules")).toBeInTheDocument();
    await waitFor(() => {
      expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalled();
    });
    expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    expect(screen.queryByText("Hermes Agent")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
  });

  it("keeps fileless tools out of pending global rule updates", async () => {
    managedRulesStateResponse = {
      ...cleanState,
      targets: [],
      summary: {
        ...cleanState.summary,
        managed_targets: 0,
        in_sync_targets: 0,
        affected_tool_ids: [],
      },
    };
    baselineState = {
      common_rule: "outdated",
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            label: "User Rules",
          },
        ],
      },
      {
        id: "trae",
        name: "Trae",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            label: "User Rules",
            source_confidence: "official_community",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["cursor", "trae"]);

    render(RulesModule);

    expect(await screen.findByText("Global Rules")).toBeInTheDocument();
    await waitFor(() => {
      expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalled();
    });
    expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
    expect(screen.queryByText("Cursor")).not.toBeInTheDocument();
    expect(screen.queryByText("Trae")).not.toBeInTheDocument();
  });

  it("keeps directory-only global rule locations out of pending global injection", async () => {
    managedRulesStateResponse = {
      ...cleanState,
      targets: [],
      summary: {
        ...cleanState.summary,
        managed_targets: 0,
        in_sync_targets: 0,
        affected_tool_ids: [],
      },
    };
    defaultRulesState = [
      {
        ...defaultRulesState[0],
        managed_targets: ["claude_code"],
      },
    ];
    baselineState = {
      common_rule: "outdated",
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["claude_code"]);

    render(RulesModule);

    expect(await screen.findByText("Global Rules")).toBeInTheDocument();
    await waitFor(() => {
      expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalled();
    });
    expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Inject" })).not.toBeInTheDocument();
  });

  it("shows missing writable global files as createable injection targets", async () => {
    const user = userEvent.setup();
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        {
          ...driftState.targets[0],
          classification: "requires_sync", issue: "create",
          reason: "file_missing",
          can_write: true,
          has_managed_block: false,
          current_block: null,
          message: "Rule target file will be created during injection",
        },
      ],
      summary: {
        ...driftState.summary,
        requires_sync_targets: 1,
        drifted_targets: 0,
        affected_tool_ids: ["codex"],
      },
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "View details" }));
    expect(screen.getByText("1 agent needs a new rule file")).toBeInTheDocument();
    expect(screen.getByText("The target rule file is missing. Confirm injection to create it.")).toBeInTheDocument();
    expect(rulesApiMocks.diffRules).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");

    expect(within(modal).getByText("/codex/AGENTS.md")).toBeInTheDocument();
    expect(within(modal).getByText("Create 1 file")).toBeInTheDocument();
    expect(within(modal).queryByText(/^Cannot inject/)).not.toBeInTheDocument();
  });

  it("uses the effective certified target when persisted injection targets are empty", async () => {
    const user = userEvent.setup();
    defaultRulesState = [
      {
        ...defaultRulesState[0],
        managed_targets: ["hermes-agent"],
      },
    ];
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    toolApiMocks.getInjectionTargets.mockResolvedValue({});
    toolStores.tools.set([
      {
        id: "hermes-agent",
        name: "Hermes Agent",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "soul",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/hermes/SOUL.md",
            label: "SOUL.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["hermes-agent"]);
    managedRulesStateResponse = {
      ...driftState,
      rule_sets: [
        {
          ...driftState.rule_sets[0],
          managed_tool_ids: ["hermes-agent"],
        },
      ],
      targets: [
        {
          ...driftState.targets[0],
          tool_id: "hermes-agent",
          tool_name: "Hermes Agent",
          target_path: "/hermes/SOUL.md",
          classification: "requires_sync", issue: "create",
          reason: "file_missing",
          can_write: true,
          has_managed_block: false,
          current_block: null,
          message: "Rule target file will be created during injection",
        },
      ],
      summary: {
        ...driftState.summary,
        requires_sync_targets: 1,
        drifted_targets: 0,
        affected_tool_ids: ["hermes-agent"],
      },
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");

    expect(within(modal).getByText("/hermes/SOUL.md")).toBeInTheDocument();
    expect(within(modal).getByText("Create 1 file")).toBeInTheDocument();
    expect(within(modal).queryByText(/^Cannot inject/)).not.toBeInTheDocument();

    await user.click(within(modal).getByRole("button", { name: "Inject 1 agent" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("hermes-agent", "/hermes/SOUL.md", "rev");
    });
  });

  it("shows pending updates as an expandable diff", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        {
          ...driftState.targets[0],
          classification: "requires_sync", issue: "change",
          reason: "missing_managed_block",
          has_managed_block: false,
          current_block: "",
        },
      ],
      summary: {
        ...driftState.summary,
        requires_sync_targets: 1,
        drifted_targets: 0,
        affected_tool_ids: ["codex"],
      },
    };
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "View details" }));
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toHaveAttribute("aria-expanded", "true");

    await waitFor(() => {
      expect(rulesApiMocks.diffRules).toHaveBeenCalledWith(
        "",
        "Rules in Codex file",
        "expected",
        "Rules in app",
      );
    });
    expect(screen.queryByText("Rules in app")).not.toBeInTheDocument();
    expect(screen.getAllByText("expected").length).toBeGreaterThan(0);
  });

  it("shows saved global source updates as an expandable diff before injection", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    rulesApiMocks.saveDefaultRule.mockImplementation((rule) => {
      defaultRulesState = defaultRulesState.map((item) => item.id === rule.id ? { ...item, ...rule } : item);
      managedRulesStateResponse = {
        ...driftState,
        targets: [
          {
            ...driftState.targets[0],
            classification: "requires_sync", issue: "change",
            reason: "pending_source",
            source_pending: true,
            expected_block: "expected after save",
            current_block: "current before save",
          },
        ],
        summary: {
          ...driftState.summary,
          requires_sync_targets: 1,
          drifted_targets: 0,
          pending_source_rule_sets: 1,
          affected_tool_ids: ["codex"],
        },
      };
      return Promise.resolve(true);
    });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toHaveAttribute("aria-expanded", "true");

    await waitFor(() => {
      expect(rulesApiMocks.diffRules).toHaveBeenCalledWith(
        "current before save",
        "Rules in Codex file",
        "expected after save",
        "Rules in app",
      );
    });
    expect(screen.getByText("current")).toBeInTheDocument();
    expect(screen.getAllByText("expected").length).toBeGreaterThan(0);
  });

  it("expands unresolved targets to show the localized detailed reason", async () => {
    const user = userEvent.setup();
    locale.set("zh");
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        {
          ...driftState.targets[0],
          classification: "unresolved", issue: "exception",
          reason: "file_missing",
          can_read: false,
          can_write: false,
          has_managed_block: false,
          current_block: null,
          message: "The target rule file does not exist.",
          target_path: "/Users/someone/.codex/AGENTS.md",
        },
      ],
      summary: {
        ...driftState.summary,
        drifted_targets: 0,
        unresolved_targets: 1,
        affected_tool_ids: ["codex"],
      },
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "查看详情" }));
    expect(screen.getByRole("button", { name: /Codex.*文件缺失/ })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("~/.codex/AGENTS.md")).toBeInTheDocument();
    expect(screen.queryByText(/\/Users\/someone/)).not.toBeInTheDocument();

    expect(screen.getByText("目标规则文件不存在。")).toBeInTheDocument();
    expect(screen.queryByText("The target rule file does not exist.")).not.toBeInTheDocument();
    expect(rulesApiMocks.diffRules).not.toHaveBeenCalled();
  });

  it("does not expose backend English messages for unconfigured targets in Chinese", async () => {
    const user = userEvent.setup();
    locale.set("zh");
    managedRulesStateResponse = {
      ...driftState,
      targets: [
        {
          ...driftState.targets[0],
          classification: "unresolved", issue: "exception",
          reason: "unconfigured_target",
          target_path: null,
          can_read: false,
          can_write: false,
          has_managed_block: false,
          current_block: null,
          message: "No injection target is configured for this tool",
        },
      ],
      summary: {
        ...driftState.summary,
        drifted_targets: 0,
        unresolved_targets: 1,
        affected_tool_ids: ["codex"],
      },
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "查看详情" }));
    expect(screen.getByRole("button", { name: /Codex.*无法更新/ })).toHaveAttribute("aria-expanded", "true");

    expect(screen.getByText("没有配置可写入的规则文件。")).toBeInTheDocument();
    expect(screen.queryByText("No injection target is configured for this tool")).not.toBeInTheDocument();
    expect(rulesApiMocks.diffRules).not.toHaveBeenCalled();
  });

  it("keeps the draft when the global rule changed elsewhere, and cancelling shows the new text", async () => {
    const user = userEvent.setup();
    const { component } = render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const opened = defaultRulesState[0].content;
    await replaceSourceEditorText(user, "my draft");

    defaultRulesState = defaultRulesState.map((rule) => rule.id === "common_rule" ? { ...rule, content: "from outside" } : rule);
    rulesApiMocks.listDefaultRules.mockClear();
    component.refreshModule();
    await waitFor(() => expect(rulesApiMocks.listDefaultRules).toHaveBeenCalled());
    rulesApiMocks.saveDefaultRule.mockRejectedValueOnce("configuration_changed");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(rulesApiMocks.saveDefaultRule).toHaveBeenLastCalledWith(expect.objectContaining({ content: "my draft" }), opened);
    expect(await screen.findByText(/The rule file changed/)).toBeInTheDocument();
    expect(screen.getByRole("textbox")).toHaveTextContent("my draft");

    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByText("from outside")).toBeInTheDocument();
  });

  it("exits global edit mode after saving and clears pending state after injection", async () => {
    const user = userEvent.setup();
    const opened = defaultRulesState[0].content;
    managedRulesStateResponse = cleanState;
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    rulesApiMocks.injectDefaultRules.mockImplementation(() => {
      managedRulesStateResponse = cleanState;
      return Promise.resolve(true);
    });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next");
    managedRulesStateResponse = driftState;
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(rulesApiMocks.saveDefaultRule).toHaveBeenCalledWith(expect.objectContaining({ content: "next" }), opened);
      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    await user.click(within(modal).getByRole("button", { name: "Inject 1 agent" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "rev");
      expect(screen.queryByText("Needs update")).not.toBeInTheDocument();
      expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    });
  });

  it("clears saved global pending after writable targets inject when exceptions remain", async () => {
    const user = userEvent.setup();
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
      { id: "trae", name: "Trae", detected: true, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["codex", "trae"]);
    managedRulesStateResponse = cleanState;
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    const traeExceptionTarget = {
      tool_id: "trae",
      tool_name: "Trae",
      target_path: null,
      rule_set_ids: ["common_rule"],
      rule_set_names: ["Global Rules"],
      classification: "unresolved", issue: "exception",
      reason: "unconfigured_target",
      can_read: false,
      can_write: false,
      source_pending: false,
      has_managed_block: false,
      expected_block: "expected",
      current_block: null,
      message: "No injection target is configured for this tool",
    };
    const cursorExceptionTarget = {
      ...traeExceptionTarget,
      tool_id: "cursor",
      tool_name: "Cursor",
      reason: "unknown_support",
      message: "Rule target support is not readable from the declared capability",
    };
    rulesApiMocks.saveDefaultRule.mockImplementation((rule) => {
      defaultRulesState = defaultRulesState.map((item) => item.id === rule.id ? { ...item, ...rule } : item);
      managedRulesStateResponse = {
        ...driftState,
        targets: [
          {
            ...driftState.targets[0],
            classification: "requires_sync", issue: "change",
            reason: "pending_source",
            source_pending: true,
            expected_block: "expected after save",
            current_block: "current before save",
          },
          { ...traeExceptionTarget, source_pending: true },
        ],
        summary: {
          ...driftState.summary,
          requires_sync_targets: 1,
          drifted_targets: 0,
          unresolved_targets: 1,
          pending_source_rule_sets: 1,
          affected_tool_ids: ["codex", "trae"],
        },
      };
      return Promise.resolve(true);
    });
    rulesApiMocks.injectDefaultRules.mockImplementation((toolId) => {
      if (toolId === "codex") {
        managedRulesStateResponse = {
          ...cleanState,
          targets: [traeExceptionTarget],
          summary: {
            ...cleanState.summary,
            in_sync_targets: 0,
            unresolved_targets: 1,
            affected_tool_ids: ["trae"],
          },
        };
      }
      return Promise.resolve(true);
    });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Trae.*Cannot update/ })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(within(modal).getByText("/codex/AGENTS.md")).toBeInTheDocument();
    expect(within(modal).getByText("No target file configured")).toBeInTheDocument();
    await user.click(within(modal).getByRole("button", { name: "Inject 1 agent" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "rev");
      expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalledWith("trae", expect.anything());
      expect(rulesApiMocks.setDefaultRuleInjectionBaselines).toHaveBeenLastCalledWith(expect.objectContaining({
        common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      }));
      expect(screen.queryByRole("button", { name: /Codex.*Needs update/ })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /Trae.*Cannot update/ })).not.toBeInTheDocument();
      expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    });

    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
      { id: "trae", name: "Trae", detected: true, rule_sources: [] },
      { id: "cursor", name: "Cursor", detected: true, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["codex", "trae", "cursor"]);
    managedRulesStateResponse = {
      ...cleanState,
      targets: [traeExceptionTarget, cursorExceptionTarget],
      summary: {
        ...cleanState.summary,
        in_sync_targets: 0,
        unresolved_targets: 2,
        affected_tool_ids: ["trae", "cursor"],
      },
    };
    await user.click(screen.getByRole("button", { name: "Refresh" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs attention")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.queryByRole("button", { name: /Trae.*Cannot update/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Cursor.*Cannot update/ })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next round");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
    });
    const nextRoundViewDetails = screen.queryByRole("button", { name: "View details" });
    if (nextRoundViewDetails) await user.click(nextRoundViewDetails);
    expect(screen.getByRole("button", { name: /Codex.*Needs update/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Trae.*Cannot update/ })).toBeInTheDocument();
  });

  it("acknowledges exception-only global injection rounds until the next change", async () => {
    const user = userEvent.setup();
    toolStores.tools.set([
      { id: "trae", name: "Trae", detected: true, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["trae"]);
    defaultRulesState = [
      {
        ...defaultRulesState[0],
        managed_targets: ["trae"],
      },
    ];
    managedRulesStateResponse = cleanState;
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    const traeExceptionTarget = {
      tool_id: "trae",
      tool_name: "Trae",
      target_path: null,
      rule_set_ids: ["common_rule"],
      rule_set_names: ["Global Rules"],
      classification: "unresolved", issue: "exception",
      reason: "unconfigured_target",
      can_read: false,
      can_write: false,
      source_pending: true,
      has_managed_block: false,
      expected_block: "expected",
      current_block: null,
      message: "No injection target is configured for this tool",
    };
    rulesApiMocks.saveDefaultRule.mockImplementation((rule) => {
      defaultRulesState = defaultRulesState.map((item) => item.id === rule.id ? { ...item, ...rule, managed_targets: ["trae"] } : item);
      managedRulesStateResponse = {
        ...cleanState,
        targets: [traeExceptionTarget],
        summary: {
          ...cleanState.summary,
          in_sync_targets: 0,
          unresolved_targets: 1,
          pending_source_rule_sets: 1,
          affected_tool_ids: ["trae"],
        },
      };
      return Promise.resolve(true);
    });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs attention")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(within(modal).getByText("No injectable targets")).toBeInTheDocument();
    expect(within(modal).getByText("No target file configured")).toBeInTheDocument();
    await user.click(within(modal).getByRole("button", { name: "Inject" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
      expect(screen.queryByText("1 agent needs attention")).not.toBeInTheDocument();
      expect(screen.getByText("No injectable targets this round; exceptions hidden until the next change")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next round");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getByText("1 agent needs attention")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "View details" }));
    expect(screen.getByRole("button", { name: /Trae.*Cannot update/ })).toBeInTheDocument();
  });

  it("opens a single tool rule directly without exposing custom rules", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [{ label: "AGENTS.md", path: "/Users/leon/.codex/AGENTS.md", content: "# Tool Rule\n\none" }],
      },
    ]);

    render(RulesModule);

    await waitFor(() => {
      expect(document.querySelector(".file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("~/.codex/AGENTS.md");
      expect(document.querySelector(".file-viewer-subtitle")).not.toHaveAttribute("title");
      expect(screen.getByText("Tool Rule")).toBeInTheDocument();
      expect(document.querySelector(".tool-rule-single-card .content-editor")).toHaveClass("unframed");
      expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("variant-navigation-backed");
      expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("with-navigation");
      expect(document.querySelector(".file-workspace-nav")).not.toBeNull();
      expect(screen.getByRole("button", { name: /^AGENTS\.md/ })).not.toHaveAttribute("title");
      expect(document.querySelector(".file-workspace-nav__path")).toBeNull();
      expect(document.querySelector(".tool-rule-single-card .item-list")).toBeNull();
      expect(screen.queryByRole("button", { name: "Back to list" })).not.toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "# Tool Rule\n\ntwo");
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("codex", "/Users/leon/.codex/AGENTS.md", "# Tool Rule\n\ntwo", "# Tool Rule\n\none", "rev");
    });

    expect(screen.queryByRole("button", { name: "Custom" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create new custom rule" })).not.toBeInTheDocument();
  });

  it("shows an explicit blank state for empty tool rule files", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("windsurf");
    toolStores.tools.set([
      {
        id: "windsurf",
        name: "Windsurf",
        detected: true,
        rule_sources: [{ label: "Global rules", path: "/Users/leon/.codeium/windsurf/memories/global_rules.md", content: "" }],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("File is empty")).toBeInTheDocument();
    expect(document.querySelector(".tool-rule-single-card .md-rendered")).toBeNull();
  });

  it("treats fileless rule models as unsupported in the user-facing Rules surface", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("cursor");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            source_confidence: "official_docs",
            notes: "Cursor User Rules are app-internal settings and do not expose a stable file-backed sync target.",
          },
        ],
      },
      {
        id: "trae",
        name: "Trae",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            source_confidence: "official_community",
            notes: "Trae global rules are not confirmed as a stable external file-backed target.",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["cursor", "trae"]);

    render(RulesModule);

    expect(await screen.findByText("This agent does not support Rules management")).toBeInTheDocument();
    expect(screen.queryByText(/built-in user rules do not support file-form sync/)).not.toBeInTheDocument();
  });

  it("collapses and restores tool file navigation without resetting the selected rule", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Agents" },
          { label: "README.md", path: "/codex/README.md", content: "# Readme" },
        ],
      },
    ]);

    render(RulesModule);

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(document.querySelector(".file-workspace-nav")).not.toBeNull();
      expect(document.querySelector(".file-viewer-identity .file-viewer-navigation-boundary-toggle")).toBeNull();
      expect(document.querySelector(".file-viewer-navigation-boundary-toggle")).not.toBeNull();
      expect(screen.getByRole("button", { name: "Collapse file tree" }).closest(".file-viewer-navigation-boundary-control")).not.toBeNull();
      expect(screen.getByRole("button", { name: "Collapse file tree" }).closest(".file-viewer-main")).toBeNull();
      expect(document.querySelector(".file-viewer-navigation-boundary-control .tooltip-host")).toBeNull();
      expect(screen.getByRole("separator", { name: "Drag to resize file tree" })).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: /^README\.md/ }));
    expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md");
    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "# Readme\n\nchanged");
    expect(screen.getByRole("button", { name: "Save changes" })).toBeInTheDocument();
    expect(screen.getByText(/Unsaved/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Collapse file tree" }));

    expect(document.querySelector(".file-workspace-nav")).toBeNull();
    expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md");
    expect(screen.getByRole("button", { name: "Save changes" })).toBeInTheDocument();
    expect(screen.getByText(/Unsaved/)).toBeInTheDocument();
    expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("navigation-collapsed");
    expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).not.toHaveClass("with-navigation");
    expect(screen.queryByRole("separator", { name: "Drag to resize file tree" })).not.toBeInTheDocument();
    expect(localStorage.getItem("modus.rules.toolFileNavigation.collapsed")).toBe("true");

    await user.click(screen.getByRole("button", { name: "Expand file tree" }));

    expect(document.querySelector(".file-workspace-nav")).not.toBeNull();
    expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md");
    expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("with-navigation");
    expect(screen.getByRole("button", { name: /^README\.md/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save changes" })).toBeInTheDocument();
    expect(screen.getByText(/Unsaved/)).toBeInTheDocument();
    expect(localStorage.getItem("modus.rules.toolFileNavigation.collapsed")).toBe("false");
  });

  it("keeps unreadable tool rules visible without opening the editor", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          {
            label: "BROKEN.md",
            path: "/codex/BROKEN.md",
            content: "",
            diagnostic: "unreadable",
          },
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Tool Rule" },
        ],
      },
    ]);

    render(RulesModule);

    const unreadableRule = await screen.findByRole("button", { name: /BROKEN\.md/ });
    expect(unreadableRule).not.toBeDisabled();
    expect(unreadableRule).toHaveAccessibleName("BROKEN.md Unreadable");
    expect(document.querySelector(".file-workspace-nav__path")).toBeNull();
    expect(screen.queryByText("/codex/BROKEN.md")).not.toBeInTheDocument();

    await user.click(unreadableRule);

    expect(rulesApiMocks.readRuleContent).not.toHaveBeenCalledWith("/codex/BROKEN.md");
    expect(document.querySelector(".tool-rule-single-card")).not.toBeNull();
    expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("BROKEN.md");
    expect(document.querySelector(".tool-rule-single-card .content-editor")).toBeNull();
  });

  it("opens tool rule cards in the page detail instead of a modal", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Cached" },
          { label: "README.md", path: "/codex/README.md", content: "# Readme" },
        ],
      },
    ]);
    rulesApiMocks.readRuleContent.mockResolvedValue({ content: "# Fresh" });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: /^AGENTS\.md/ }));

    await waitFor(() => {
      expect(rulesApiMocks.readRuleContent).toHaveBeenCalledWith("/codex/AGENTS.md");
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(screen.getByText("Fresh")).toBeInTheDocument();
      expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("variant-navigation-backed");
      expect(document.querySelector(".tool-rule-single-card .file-viewer-shell")).toHaveClass("with-navigation");
      expect(document.querySelector(".editor-modal")).toBeNull();
      expect(document.querySelector(".overlay .editor-modal")).toBeNull();
      expect(screen.queryByRole("button", { name: "Back to list" })).not.toBeInTheDocument();
    });

    expect(await screen.findByRole("button", { name: /^README\.md/ })).toBeInTheDocument();
  });

  it("restores the last selected tool rule file per tool", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Agents" },
          { label: "README.md", path: "/codex/README.md", content: "# Readme" },
        ],
      },
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [
          { label: "CURSOR.md", path: "/cursor/CURSOR.md", content: "# Cursor" },
        ],
      },
    ]);
    rulesApiMocks.readRuleContent.mockImplementation((path) => Promise.resolve({ content: `# ${path.split("/").pop()}` }));

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: /^README\.md/ }));
    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md");
    });

    toolStores.activeToolId.set("cursor");
    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("CURSOR.md");
    });

    toolStores.activeToolId.set("codex");
    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md");
    });
  });

  it("asks before another file, tool or tab replaces a tool rule draft", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    const capabilities = [{ id: "global-rule", kind: "global_rule", scope: "global", access: "writable", format: "markdown", source_path: "/codex/AGENTS.md" }];
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, capabilities, rule_sources: [
        { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Agents" },
        { label: "README.md", path: "/codex/README.md", content: "# Readme" },
      ] },
      { id: "cursor", name: "Cursor", detected: true, rule_sources: [{ label: "CURSOR.md", path: "/cursor/CURSOR.md", content: "# Cursor" }] },
    ]);
    rulesApiMocks.readRuleContent.mockImplementation((path) => Promise.resolve({ content: `# ${path.split("/").pop()}` }));
    const ask = vi.fn().mockResolvedValue(false);
    setDiscardPrompt(ask);
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: /^AGENTS\.md/ }));
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const editor = screen.getByRole("textbox");
    await user.click(editor);
    await user.paste("DRAFT");

    for (const name of [/^README\.md/, "Cursor", "Global"]) await user.click(screen.getByRole("button", { name }));
    expect(ask).toHaveBeenCalledTimes(3);
    expect(screen.getByRole("textbox")).toHaveTextContent("DRAFT");

    ask.mockResolvedValue(true);
    await user.click(screen.getByRole("button", { name: /^README\.md/ }));
    await waitFor(() => expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("README.md"));
    expect(document.body.textContent).not.toContain("DRAFT");
    setDiscardPrompt(null);
  });

  it("renders folder-backed tool rules as one file tree and opens the selected file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("openclaw");
    toolStores.tools.set([
      {
        id: "openclaw",
        name: "OpenClaw",
        detected: true,
        rule_sources: [
          { label: "ROOT.md", path: "/openclaw/ROOT.md", group: "", content: "# Root" },
          { label: "AGENTS.md", path: "/openclaw/workspace/AGENTS.md", group: "workspace", content: "# Workspace" },
          { label: "NOTES.md", path: "/openclaw/workspace/NOTES.md", group: "workspace", content: "# Notes\n\nnext" },
          { label: "2026-03-18-edge-history.md", path: "/openclaw/workspace-mac/memory/2026-03-18-edge-history.md", group: "workspace-mac/memory", content: "# Memory" },
        ],
      },
    ]);
    rulesApiMocks.readRuleContent.mockResolvedValue({ content: "# Fresh Workspace" });

    render(RulesModule);

    expect(await screen.findByRole("button", { name: /workspace.*2 files/ })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: /workspace-mac.*1 file/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /memory.*1 file/ })).toBeInTheDocument();
    const memoryDirectory = screen.getByRole("button", { name: /memory.*1 file/ });
    expect(memoryDirectory).not.toHaveAttribute("title");
    expect(memoryDirectory.getAttribute("style")).toContain("--file-workspace-row-padding: 32px");
    expect(document.querySelector(".file-workspace-nav")).not.toBeNull();
    expect(document.querySelector(".file-workspace-nav__path")).toBeNull();
    expect(document.querySelector(".file-workspace-nav__chevron")).toBeNull();
    expect(document.querySelectorAll(".file-workspace-nav__folder-icon")).toHaveLength(3);
    expect(document.querySelectorAll(".file-workspace-nav__row--file")).toHaveLength(4);
    expect(document.querySelector(".tool-rule-tree")).toBeNull();
    expect(document.querySelector(".tool-rule-root-files")).toBeNull();
    expect(screen.getAllByText("ROOT.md").length).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: /workspace-mac.*1 file/ }));
    expect(screen.queryByRole("button", { name: /memory.*1 file/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /workspace-mac.*1 file/ }));
    expect(screen.getByRole("button", { name: /memory.*1 file/ })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /AGENTS\.md/ }));

    await waitFor(() => {
      expect(rulesApiMocks.readRuleContent).toHaveBeenCalledWith("/openclaw/workspace/AGENTS.md");
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(screen.getByText("Fresh Workspace")).toBeInTheDocument();
    });
  });

  it("keeps OpenClaw trusted AGENTS name fixed while ordinary workspace rules can rename", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("openclaw");
    toolStores.tools.set([
      {
        id: "openclaw",
        name: "OpenClaw",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/openclaw/workspace/AGENTS.md", group: "workspace", content: "# Workspace" },
          { label: "NOTES.md", path: "/openclaw/workspace/NOTES.md", group: "workspace", content: "# Notes" },
        ],
        capabilities: [
          {
            id: "workspace-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/openclaw/workspace",
            label: "Workspace rules",
            source_confidence: "official_community",
          },
          {
            id: "trusted-workspace-agents",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/openclaw/workspace/AGENTS.md",
            label: "Workspace AGENTS.md",
            source_confidence: "official_community",
          },
        ],
      },
    ]);

    render(RulesModule);

    await fireEvent.contextMenu(await screen.findByRole("button", { name: /^AGENTS\.md/ }), { clientX: 120, clientY: 150 });
    expect(screen.queryByRole("button", { name: "Rename" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Delete" })).toBeInTheDocument();

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^NOTES\.md/ }), { clientX: 120, clientY: 180 });
    expect(screen.getByRole("button", { name: "Rename" })).toBeInTheDocument();
  });

  it("creates a new file under an existing folder-backed tool rule directory", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "team.md", path: "/claude/rules/team.md", group: "", content: "# Team" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    expect(within(dialog).getByText("Claude Code")).toBeInTheDocument();
    expect(within(dialog).queryByRole("combobox")).not.toBeInTheDocument();
    expect(within(dialog).getByText("/claude/rules")).toBeInTheDocument();
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Create and edit" })).toBeDisabled();
    expect(within(dialog).getByText(".md")).toBeVisible();
    await user.type(nameInput, "bad/name");
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Enter a valid file name.");
    await user.clear(nameInput);
    await user.type(nameInput, "NEW.md");
    expect(within(dialog).getByText(".md")).not.toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("NEW.md");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^NEW\.md/ })).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("claude_code", "/claude/rules/NEW.md", "", "rev");
    });

    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("claude_code", "/claude/rules/NEW.md", "", "", "rev");
    });
  });

  it("blocks creating a case-variant duplicate from the create dialog", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "Test.md", path: "/claude/rules/Test.md", group: "", content: "# Existing" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    await user.type(within(dialog).getByRole("textbox", { name: "File name" }), "test");

    expect(within(dialog).getByText("/claude/rules/test.md")).toBeInTheDocument();
    expect(within(dialog).getByText("A rule file already exists at this location.")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Create and edit" })).toBeDisabled();
  });

  it("keeps delete available in the tree when a source cannot create", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
            action_evidence: [
              { action: "view", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);
    rulesApiMocks.deleteRuleEntry.mockImplementation((toolId, path) => Promise.resolve({
      deletes: [path],
      changes: [{ action: "delete", changeKind: "delete", subject: toolId, path, entryKind: "file" }],
    }));

    render(RulesModule);

    const directoryRow = await screen.findByRole("button", { name: /team.*1 file/ });
    await fireEvent.contextMenu(directoryRow, { clientX: 120, clientY: 120 });

    expect(screen.queryByRole("button", { name: "New rule file" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "New folder" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Delete" })).toBeInTheDocument();

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^rule\.md/ }), { clientX: 120, clientY: 150 });

    expect(screen.queryByRole("button", { name: "Rename" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await screen.findByText("Delete rule file");
    await user.click(screen.getByRole("button", { name: "Delete" }));

    await waitFor(() => {
      expect(rulesApiMocks.deleteRuleEntry).toHaveBeenNthCalledWith(1, "claude_code", "/claude/rules/team/rule.md", true);
      expect(rulesApiMocks.deleteRuleEntry).toHaveBeenNthCalledWith(2, "claude_code", "/claude/rules/team/rule.md", false, "rev");
    });
  });

  it("cancels file delete without executing the destructive action", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    rulesApiMocks.deleteRuleEntry.mockImplementation((toolId, path) => Promise.resolve({
      deletes: [path],
      changes: [{ action: "delete", changeKind: "delete", subject: toolId, path, entryKind: "file" }],
    }));

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: /^rule\.md/ }));
    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("rule.md");
    });

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^rule\.md/ }), { clientX: 120, clientY: 150 });
    await user.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = (await screen.findByText("Delete rule file")).closest(".modal");
    await user.click(within(dialog).getByText("Cancel").closest("button"));

    await waitFor(() => {
      expect(rulesApiMocks.deleteRuleEntry).toHaveBeenCalledTimes(1);
      expect(rulesApiMocks.deleteRuleEntry).toHaveBeenCalledWith("claude_code", "/claude/rules/team/rule.md", true);
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("rule.md");
    });
  });

  it("shows discovered empty directories as folders instead of files", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          {
            label: "empty",
            path: "/claude/rules/team/empty",
            group: "team/empty",
            format: "Directory",
            content: "",
          },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
            action_evidence: [
              { action: "view", supported: true },
              { action: "create", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByRole("button", { name: /empty.*0 files/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^empty$/ })).not.toBeInTheDocument();
    expect(screen.getAllByText("Select a file").length).toBeGreaterThan(0);
    expect(rulesApiMocks.readRuleContent).not.toHaveBeenCalled();
  });

  it("marks the effective injection target and can set a normal file as the Global Rule file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Default" },
          { label: "team.md", path: "/codex/rules/team.md", group: "rules", content: "# Team" },
        ],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
          {
            id: "rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/codex/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStoreMocks.loadTools
      .mockImplementationOnce(() => {
        const [tool] = get(toolStores.tools);
        const updated = {
          ...tool,
          capabilities: [
            ...tool.capabilities,
            {
              id: "user-configured-global-rule-target",
              kind: "rule",
              scope: "global",
              access: "writable",
              format: "markdown",
              source_path: "/codex/rules/team.md",
              label: "Custom Global Rule target",
              source_confidence: "user_configured",
            },
          ],
        };
        toolStores.tools.set([updated]);
        return Promise.resolve([updated]);
      })
      .mockImplementationOnce(() => {
        const [tool] = get(toolStores.tools);
        const updated = {
          ...tool,
          capabilities: tool.capabilities.filter((capability) => capability.id !== "user-configured-global-rule-target"),
        };
        toolStores.tools.set([updated]);
        return Promise.resolve([updated]);
      });

    render(RulesModule);

    expect(await screen.findByRole("button", { name: /AGENTS\.md.*Injection target/ })).toBeInTheDocument();

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^AGENTS\.md.*Injection target/ }), { clientX: 120, clientY: 120 });
    expect(screen.queryByRole("button", { name: "Set as Global Rule file" })).not.toBeInTheDocument();

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^team\.md/ }), { clientX: 120, clientY: 150 });
    await user.click(screen.getByRole("button", { name: "Set as Global Rule file" }));

    await waitFor(() => {
      expect(toolApiMocks.setInjectionTarget).toHaveBeenCalledWith("codex", "/codex/rules/team.md");
      expect(toolStoreMocks.loadTools).toHaveBeenCalled();
      expect(screen.getByText("Set as Global Rule file.")).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /team\.md.*Injection target/ })).toBeInTheDocument();
    });

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^AGENTS\.md$/ }), { clientX: 120, clientY: 120 });
    await user.click(screen.getByRole("button", { name: "Set as Global Rule file" }));

    await waitFor(() => {
      expect(toolApiMocks.setInjectionTarget).toHaveBeenLastCalledWith("codex", "");
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /AGENTS\.md.*Injection target/ })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: /^team\.md$/ })).toBeInTheDocument();
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("marks only the user-configured injection target when it replaces the certified default", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Default" },
          { label: "team.md", path: "/codex/rules/team.md", group: "rules", content: "# Team" },
        ],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
          {
            id: "rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/codex/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
          {
            id: "user-configured-global-rule-target",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/rules/team.md",
            label: "Custom Global Rule target",
            source_confidence: "user_configured",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByRole("button", { name: /team\.md.*Injection target/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^AGENTS\.md$/ })).toBeInTheDocument();
  });

  it("restores the OpenClaw certified default target from the file tree after a custom target override", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("openclaw");
    toolStores.tools.set([
      {
        id: "openclaw",
        name: "OpenClaw",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/openclaw/workspace/AGENTS.md", content: "# Agents" },
          { label: "BOOTSTRAP.md", path: "/openclaw/workspace/BOOTSTRAP.md", content: "# Bootstrap" },
        ],
        capabilities: [
          {
            id: "workspace-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/openclaw/workspace",
            label: "Workspace rules",
            source_confidence: "official_community",
          },
          {
            id: "trusted-workspace-agents",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/openclaw/workspace/AGENTS.md",
            label: "Workspace AGENTS.md",
            source_confidence: "official_community",
          },
          {
            id: "user-configured-global-rule-target",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/openclaw/workspace/BOOTSTRAP.md",
            label: "Custom Global Rule target",
            source_confidence: "user_configured",
          },
        ],
      },
    ]);
    toolStoreMocks.loadTools.mockImplementationOnce(() => {
      const [tool] = get(toolStores.tools);
      const updated = {
        ...tool,
        capabilities: tool.capabilities.filter((capability) => capability.id !== "user-configured-global-rule-target"),
      };
      toolStores.tools.set([updated]);
      return Promise.resolve([updated]);
    });

    render(RulesModule);

    expect(await screen.findByRole("button", { name: /BOOTSTRAP\.md.*Injection target/ })).toBeInTheDocument();

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^AGENTS\.md$/ }), { clientX: 120, clientY: 120 });
    await user.click(screen.getByRole("button", { name: "Set as Global Rule file" }));

    await waitFor(() => {
      expect(toolApiMocks.setInjectionTarget).toHaveBeenCalledWith("openclaw", "");
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /AGENTS\.md.*Injection target/ })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: /^BOOTSTRAP\.md$/ })).toBeInTheDocument();
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("offers creation for missing writable official targets", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByRole("button", { name: "New rule" })).toBeInTheDocument();
  });

  it("creates folders and renames files from the tree context menu", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    rulesApiMocks.renameRuleEntry.mockResolvedValue("/claude/rules/team/renamed.md");

    render(RulesModule);

    const rootRow = await screen.findByRole("button", { name: /^rules.*1 file/ });
    await fireEvent.contextMenu(rootRow, { clientX: 120, clientY: 110 });
    expect(screen.getByRole("button", { name: "New folder" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Rename" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");

    const directoryRow = await screen.findByRole("button", { name: /team.*1 file/ });
    await fireEvent.contextMenu(directoryRow, { clientX: 120, clientY: 120 });
    await user.click(screen.getByRole("button", { name: "New folder" }));
    let dialog = await screen.findByRole("dialog", { name: "New folder" });
    await user.type(within(dialog).getByRole("textbox", { name: "Folder name" }), "qa");
    await user.click(within(dialog).getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(rulesApiMocks.createRuleDirectory).toHaveBeenCalledWith("claude_code", "/claude/rules/team/qa");
    });

    await fireEvent.contextMenu(screen.getByRole("button", { name: /^rule\.md/ }), { clientX: 120, clientY: 150 });
    await user.click(screen.getByRole("button", { name: "Rename" }));
    dialog = await screen.findByRole("dialog", { name: "Rename" });
    const renameInput = within(dialog).getByRole("textbox", { name: "File name" });
    await user.clear(renameInput);
    await user.type(renameInput, "renamed");
    await user.click(within(dialog).getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(rulesApiMocks.renameRuleEntry).toHaveBeenCalledWith("claude_code", "/claude/rules/team/rule.md", "renamed.md", "rev");
    });
  });

  it("auto-dismisses successful tool rule action feedback", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    rulesApiMocks.renameRuleEntry.mockResolvedValue("/claude/rules/team/renamed.md");

    render(RulesModule);

    await fireEvent.contextMenu(await screen.findByRole("button", { name: /^rule\.md/ }), { clientX: 120, clientY: 150 });
    await user.click(screen.getByRole("button", { name: "Rename" }));
    const dialog = await screen.findByRole("dialog", { name: "Rename" });
    const renameInput = within(dialog).getByRole("textbox", { name: "File name" });
    await user.clear(renameInput);
    await user.type(renameInput, "renamed");
    await user.click(within(dialog).getByRole("button", { name: "Confirm" }));

    expect(await screen.findByText("Renamed.")).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByText("Renamed.")).not.toBeInTheDocument();
    }, { timeout: 4000 });
  });

  it("keeps failed tool rule action feedback visible", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    const setTimeoutSpy = vi.spyOn(globalThis, "setTimeout");
    rulesApiMocks.renameRuleEntry.mockRejectedValue(new Error("rename failed"));

    try {
      render(RulesModule);

      await fireEvent.contextMenu(await screen.findByRole("button", { name: /^rule\.md/ }), { clientX: 120, clientY: 150 });
      await user.click(screen.getByRole("button", { name: "Rename" }));
      const dialog = await screen.findByRole("dialog", { name: "Rename" });
      const renameInput = within(dialog).getByRole("textbox", { name: "File name" });
      await user.clear(renameInput);
      await user.type(renameInput, "renamed");
      await user.click(within(dialog).getByRole("button", { name: "Confirm" }));

      expect(await screen.findByText(/Action failed:/)).toBeInTheDocument();
      expect(screen.getByText(/rename failed/)).toBeInTheDocument();
      expect(setTimeoutSpy).not.toHaveBeenCalledWith(expect.any(Function), 3000);
    } finally {
      setTimeoutSpy.mockRestore();
    }
  });

  it("blocks case-variant duplicates from the tree new-file action", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "Test.md", path: "/claude/rules/team/Test.md", group: "team", content: "# Existing" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    const directoryRow = await screen.findByRole("button", { name: /team.*1 file/ });
    await fireEvent.contextMenu(directoryRow, { clientX: 120, clientY: 120 });
    await user.click(screen.getByRole("button", { name: "New rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "New rule file" });
    await user.type(within(dialog).getByRole("textbox", { name: "File name" }), "test");

    expect(within(dialog).getByText("/claude/rules/team/test.md")).toBeInTheDocument();
    expect(within(dialog).getByText("A rule file already exists at this location.")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Confirm" })).toBeDisabled();
  });

  it("does not show a creation menu from blank tree space", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "rule.md", path: "/claude/rules/team/rule.md", group: "team", content: "# Rule" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: /^rule\.md/ }));
    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("rule.md");
    });

    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 140, clientY: 260 });
    document.querySelector(".file-workspace-nav__list")?.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
    expect(screen.queryByRole("button", { name: "New folder" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "New rule file" })).not.toBeInTheDocument();
    expect(rulesApiMocks.createRuleDirectory).not.toHaveBeenCalled();
  });

  it("does not expose the create entry on Global rules", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("global");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await screen.findByRole("button", { name: "Global" });
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Agents" }));
    expect(await screen.findByRole("button", { name: "Create rule file" })).toBeInTheDocument();
  });

  it("shows one actionable empty state for WorkBuddy AI with no confirmed account", async () => {
    const user = userEvent.setup();
    const onRefresh = vi.fn();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy-ai");
    toolStores.tools.set([{ id: "workbuddy-ai", name: "WorkBuddy AI", detected: true, rule_sources: [] }]);
    render(RulesModule, { props: { onRefresh } });
    const empty = (await screen.findByText("Rule file location unknown")).parentElement;
    expect(screen.getAllByText(/couldn’t confirm the WorkBuddy AI account/)).toHaveLength(1);
    expect(screen.queryByText("This agent does not support Rules management")).not.toBeInTheDocument();
    await user.click(within(empty).getByRole("button", { name: "Refresh" }));
    expect(onRefresh).toHaveBeenCalledOnce();
    await user.click(within(empty).getByRole("button", { name: "Open agent settings" }));
    expect(get(toolStores.activeView)).toBe("settings");
    expect(get(focusedSettingsToolId)).toBe("workbuddy-ai");
    focusedSettingsToolId.set(null);
    toolStores.activeView.set("rules");
    activeSettingsTab.set("general");
  });

  it("offers tool settings when there is no configured source", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("custom");
    toolStores.tools.set([{ id: "custom", name: "Custom", detected: true, rule_sources: [] }]);
    render(RulesModule);
    expect(await screen.findByText("No rule file selected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open agent settings" })).toBeInTheDocument();
  });

  it("hides creation when only a different tool can create", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("cursor");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            label: "User Rules",
          },
        ],
      },
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("This agent does not support Rules management")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "New rule" })).not.toBeInTheDocument();
  });

  it("closes the create dialog without opening a draft or writing a file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    await user.type(within(dialog).getByRole("textbox", { name: "File name" }), "cancelled.md");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));

    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Create rule file" })).not.toBeInTheDocument();
    });
    expect(document.querySelector(".tool-rule-single-card")).toBeNull();
    expect(screen.getByText("No rule files yet")).toBeInTheDocument();
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
  });

  it("closes the create dialog if the active tool changes", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });

    expect(within(dialog).getByText("/codex/AGENTS.md")).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox", { name: "File name" })).not.toBeInTheDocument();

    expect(within(dialog).queryByRole("combobox", { name: "Agent" })).not.toBeInTheDocument();
    toolStores.activeToolId.set("claude_code");
    await waitFor(() => expect(dialog).not.toBeInTheDocument());
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
    await user.click(await screen.findByRole("button", { name: "New rule" }));
    const nextDialog = await screen.findByRole("dialog", { name: "Create rule file" });

    expect(within(nextDialog).getByText("/claude/rules")).toBeInTheDocument();
    const fileInput = within(nextDialog).getByRole("textbox", { name: "File name" });
    expect(fileInput).toHaveValue("");
  });

  it("supports child-folder placement only as part of creating a file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });

    const addFolder = () => within(dialog).getByRole("button", { name: "New subfolder" });
    expect(within(dialog).queryByRole("checkbox")).not.toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "File name" }), "NEW");
    await user.click(addFolder());
    expect(within(dialog).getByRole("textbox", { name: "Folder name" })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "Create and edit" })).toBeDisabled();
    await user.keyboard("draft");
    expect(within(dialog).getByText("/claude/rules/draft/NEW.md")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Cancel new subfolder" }));
    expect(addFolder()).toHaveFocus();
    expect(within(dialog).getByText("/claude/rules/NEW.md")).toBeInTheDocument();
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
    await user.click(addFolder());
    expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument();
    expect(within(dialog).getByPlaceholderText("Enter a folder name")).toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "Folder name" }), "team");
    expect(within(dialog).getByText("/claude/rules/team/NEW.md")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("NEW.md");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^NEW\.md/ })).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("claude_code", "/claude/rules/team/NEW.md", "", "rev");
    });

    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("claude_code", "/claude/rules/team/NEW.md", "", "", "rev");
    });
  });

  it("creates Copilot instruction rules with the verified instructions suffix", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("github-copilot");
    toolStores.tools.set([
      {
        id: "github-copilot",
        name: "GitHub Copilot",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "rule-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "instructions_markdown",
            source_path: "/copilot/instructions",
            label: "Instruction files",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "view", supported: true },
              { action: "read", supported: true },
              { action: "diagnose", supported: true },
              { action: "create", supported: true },
              { action: "edit", supported: true },
              { action: "save", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    expect(nameInput).toHaveAttribute("placeholder", "Enter a file name");
    expect(within(dialog).getByText(".instructions.md")).toBeVisible();
    await user.type(nameInput, "team");
    expect(within(dialog).getByText("/copilot/instructions/team.instructions.md")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));
    expect(await screen.findByRole("button", { name: /^team\.instructions\.md/ })).toBeInTheDocument();
    expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith(
      "github-copilot",
      "/copilot/instructions/team.instructions.md",
      "", "rev");
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith(
        "github-copilot",
        "/copilot/instructions/team.instructions.md",
        "", "", "rev");
    });
  });

  it("keeps a newly created file in navigation when editing is canceled", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("github-copilot");
    toolStores.tools.set([
      {
        id: "github-copilot",
        name: "GitHub Copilot",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "rule-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "instructions_markdown",
            source_path: "/copilot/instructions",
            label: "Instruction files",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "view", supported: true },
              { action: "read", supported: true },
              { action: "diagnose", supported: true },
              { action: "create", supported: true },
              { action: "edit", supported: true },
              { action: "save", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);

    const view = render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    await user.type(within(dialog).getByRole("textbox", { name: "File name" }), "draft");
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));

    expect(await screen.findByRole("button", { name: /^draft\.instructions\.md/ })).toBeInTheDocument();
    expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("github-copilot", "/copilot/instructions/draft.instructions.md", "", "rev");
    await view.rerender({ searchOpen: true, globalSearchQuery: "draft" });
    const resultsRegion = await screen.findByRole("region", { name: "Current file tree search results" });
    expect(within(resultsRegion).getByRole("button", { name: /draft\.instructions\.md/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /^draft\.instructions\.md/ })).toBeInTheDocument();
      expect(screen.queryByText("EDITING")).not.toBeInTheDocument();
    });
  });

  it.each([
    ["codebuddy", "user-rules-directory", ""],
    ["cursor", "cursor-user-rules", "---\nalwaysApply: true\n---\n\n"],
  ])("creates %s rules with the native MDC defaults", async (toolId, sourceId, initial) => {
    const root = "/" + toolId + "/rules";
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set(toolId);
    toolStores.tools.set([
      {
        id: toolId,
        name: toolId,
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: sourceId,
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "mdc",
            source_path: root,
            label: "User Rules",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "view", supported: true },
              { action: "read", supported: true },
              { action: "diagnose", supported: true },
              { action: "create", supported: true },
              { action: "edit", supported: true },
              { action: "save", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    if (toolId === "cursor") {
      expect(within(dialog).getByRole("button", { name: "New subfolder" })).toBeInTheDocument();
    }
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    expect(nameInput).toHaveAttribute("placeholder", "Enter a file name");
    expect(within(dialog).getByText(".mdc")).toBeVisible();
    await user.type(nameInput, "team");
    expect(within(dialog).getByText(root + "/team.mdc")).toBeInTheDocument();

    await user.clear(nameInput);
    await user.type(nameInput, "team.mdc");
    expect(within(dialog).getByText(root + "/team.mdc")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith(toolId, root + "/team.mdc", initial, "rev");
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith(toolId, root + "/team.mdc", initial, initial, "rev");
    });
  });

  it("creates MDC files from the rule tree new-file action", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codebuddy");
    toolStores.tools.set([
      {
        id: "codebuddy",
        name: "CodeBuddy",
        detected: true,
        rule_sources: [
          { label: "existing.mdc", path: "/codebuddy/rules/team/existing.mdc", group: "team", content: "# Existing" },
        ],
        capabilities: [
          {
            id: "user-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "mdc",
            source_path: "/codebuddy/rules",
            label: "User Rules",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "view", supported: true },
              { action: "read", supported: true },
              { action: "diagnose", supported: true },
              { action: "create", supported: true },
              { action: "edit", supported: true },
              { action: "save", supported: true },
              { action: "delete", supported: true },
            ],
          },
        ],
      },
    ]);

    render(RulesModule);

    const directoryRow = await screen.findByRole("button", { name: /team.*1 file/ });
    await fireEvent.contextMenu(directoryRow, { clientX: 120, clientY: 120 });
    await user.click(screen.getByRole("button", { name: "New rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "New rule file" });
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    expect(nameInput).toHaveAttribute("placeholder", "Enter a file name");
    await user.type(nameInput, "frontend");
    expect(within(dialog).getByText("/codebuddy/rules/team/frontend.mdc")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("frontend.mdc");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^frontend\.mdc/ })).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("codebuddy", "/codebuddy/rules/team/frontend.mdc", "", "rev");
    });

    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("codebuddy", "/codebuddy/rules/team/frontend.mdc", "", "", "rev");
    });
  });

  it("returns to the tool rule list when a created file makes the refreshed source set multi-file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    const refreshedTools = [
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "team.md", path: "/claude/rules/team.md", group: "", content: "# Team" },
          { label: "NEW.md", path: "/claude/rules/NEW.md", group: "", content: "# New" },
        ],
        capabilities: [
          {
            id: "global-rules-directory",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ];
    toolStores.tools.set([
      {
        ...refreshedTools[0],
        rule_sources: [
          { label: "team.md", path: "/claude/rules/team.md", group: "", content: "# Team" },
        ],
      },
    ]);
    toolStoreMocks.loadTools.mockImplementation(() => {
      toolStores.tools.set(refreshedTools);
      return Promise.resolve(refreshedTools);
    });

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    await user.clear(nameInput);
    await user.type(nameInput, "NEW.md");
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));
    await replaceSourceEditorText(user, "# New");
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("claude_code", "/claude/rules/NEW.md", "", "rev");
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("claude_code", "/claude/rules/NEW.md", "# New", "", "rev");
      expect(screen.getByRole("button", { name: /NEW\.md/ })).toBeInTheDocument();
      expect(document.querySelector(".tool-rule-single-card")).not.toBeNull();
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("NEW.md");
    });
  });

  it("keeps current-tree search results separate from tree expansion and opens matched files", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("openclaw");
    toolStores.tools.set([
      {
        id: "openclaw",
        name: "OpenClaw",
        detected: true,
        rule_sources: [
          { label: "AGENTS.md", path: "/openclaw/workspace/AGENTS.md", group: "workspace", content: "# Workspace" },
          { label: "MAC.md", path: "/openclaw/workspace-mac/MAC.md", group: "workspace-mac", content: "# Mac" },
          { label: "2026-03-18-edge-history.md", path: "/openclaw/workspace-mac/memory/2026-03-18-edge-history.md", group: "workspace-mac/memory", content: "# Edge" },
        ],
      },
    ]);

    const view = render(RulesModule);
    const workspaceMac = await screen.findByRole("button", { name: /workspace-mac.*2 files/ });
    await user.click(workspaceMac);
    expect(screen.queryByRole("button", { name: /memory.*1 file/ })).not.toBeInTheDocument();

    await view.rerender({ searchOpen: true, globalSearchQuery: "edge" });

    expect(await screen.findByRole("region", { name: "Current file tree search results" })).toBeInTheDocument();
    let nav = document.querySelector(".file-workspace-nav");
    expect(within(nav).getByRole("button", { name: /workspace-mac.*2 files/ })).toHaveAttribute("aria-expanded", "false");
    expect(within(nav).queryByRole("button", { name: /memory.*1 file/ })).not.toBeInTheDocument();
    expect(within(nav).queryByRole("button", { name: /2026-03-18-edge-history\.md/ })).not.toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: /AGENTS\.md/ })).toBeInTheDocument();
    expect(within(nav).queryByRole("button", { name: /MAC\.md/ })).not.toBeInTheDocument();

    let resultsRegion = screen.getByRole("region", { name: "Current file tree search results" });
    await user.click(document.querySelector(".file-viewer-main"));
    expect(screen.queryByRole("region", { name: "Current file tree search results" })).not.toBeInTheDocument();
    await user.click(screen.getByPlaceholderText("Search current file tree"));
    resultsRegion = await screen.findByRole("region", { name: "Current file tree search results" });
    const resultButton = within(resultsRegion).getAllByRole("button", { name: /2026-03-18-edge-history\.md/ })[0];
    await user.click(resultButton);
    expect(screen.queryByRole("region", { name: "Current file tree search results" })).not.toBeInTheDocument();

    nav = document.querySelector(".file-workspace-nav");
    expect(within(nav).getByRole("button", { name: /workspace-mac.*2 files/ })).toHaveAttribute("aria-expanded", "true");
    expect(within(nav).getByRole("button", { name: /memory.*1 file/ })).toHaveAttribute("aria-expanded", "true");
    expect(within(nav).getByRole("button", { name: /2026-03-18-edge-history\.md/ })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Collapse file tree" }));
    expect(document.querySelector(".file-workspace-nav")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Expand file tree" }));
    nav = document.querySelector(".file-workspace-nav");
    expect(within(nav).getByRole("button", { name: /workspace-mac.*2 files/ })).toHaveAttribute("aria-expanded", "true");
    expect(within(nav).getByRole("button", { name: /memory.*1 file/ })).toHaveAttribute("aria-expanded", "true");
    expect(within(nav).getByRole("button", { name: /2026-03-18-edge-history\.md/ })).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: /AGENTS\.md/ })).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: /MAC\.md/ })).toBeInTheDocument();
  });

  it("keeps sync diagnostics out of the Tools tab", async () => {
    managedRulesStateResponse = driftState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("No rule files yet")).toBeInTheDocument();
    expect(screen.queryByText("1 agent needs a rule update")).not.toBeInTheDocument();
    expect(screen.queryByText("Managed block drifted")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Create rule file" })).toBeInTheDocument();
  });

  it("creates a missing writable tool rule file and opens it for editing", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            label: "AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    await user.click(await screen.findByRole("button", { name: "Create and edit" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "", "rev");
    });

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("AGENTS.md");
      expect(screen.queryByText("EDITING")).not.toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Create rule file" }));
    await user.click(await screen.findByRole("button", { name: "Create and edit" }));
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "", "rev");
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "", "", "rev");
    });
  });

  it("defaults Claude creation to CLAUDE.md when the official file is missing", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "CLAUDE.md", path: "/claude/rules/CLAUDE.md", group: "", content: "# Team" },
        ],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/claude/CLAUDE.md",
            label: "CLAUDE.md",
            source_confidence: "official_docs",
          },
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));

    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    const locationSelect = within(dialog).getByLabelText("Location");
    expect(locationSelect).toHaveValue("global-rule::/claude/CLAUDE.md");
    expect(within(locationSelect).getByRole("option", { name: "/claude/CLAUDE.md" })).toBeInTheDocument();
    expect(within(locationSelect).getByRole("option", { name: "/claude/rules" })).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox", { name: "File name" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("CLAUDE.md");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("claude_code", "/claude/CLAUDE.md", "", "rev");
    });

    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("claude_code", "/claude/CLAUDE.md", "", "", "rev");
    });
  });

  it("opens the requested Claude directory file instead of the existing CLAUDE.md file", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("claude_code");
    toolStores.tools.set([
      {
        id: "claude_code",
        name: "Claude Code",
        detected: true,
        rule_sources: [
          { label: "CLAUDE.md", path: "/claude/CLAUDE.md", group: "", content: "# Existing" },
        ],
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/claude/CLAUDE.md",
            label: "CLAUDE.md",
            source_confidence: "official_docs",
          },
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/claude/rules",
            label: "Rules directory",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("CLAUDE.md");
    });

    await user.click(screen.getByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    expect(within(dialog).getByText("/claude/rules")).toBeInTheDocument();
    const nameInput = within(dialog).getByRole("textbox", { name: "File name" });
    await user.type(nameInput, "test.md");
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));

    await waitFor(() => {
      expect(document.querySelector(".tool-rule-single-card .file-viewer-title")?.textContent).toBe("test.md");
      expect(screen.getByText("EDITING")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^test\.md/ })).toBeInTheDocument();
      expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("claude_code", "/claude/rules/test.md", "", "rev");
    });
  });

  it("keeps tools with no connected rule source explanatory", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("cursor");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            label: "User Rules",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("This agent does not support Rules management")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();
    expect(document.querySelector(".tool-rule-tree")).toBeNull();
    expect(screen.queryByText("Project Rules")).not.toBeInTheDocument();
  });

  it("treats unknown rule capability as unsupported in the user-facing Rules surface", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("unknown-rules");
    toolStores.managedToolIds.set(["unknown-rules"]);
    toolStores.tools.set([
      {
        id: "unknown-rules",
        name: "Unknown Rules",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "rules",
            kind: "rule",
            scope: "global",
            access: "unknown",
            format: "unknown",
            source_path: "",
            source_confidence: "unknown",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("This agent does not support Rules management")).toBeInTheDocument();
    expect(screen.queryByText("Rule management is not confirmed for this tool")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();
  });

  it("updates the open global targets dialog on a WorkBuddy account refresh", async () => {
    const user = userEvent.setup();
    const setTarget = (path) => {
      managedRulesStateResponse = { ...cleanState, targets: path ? [{
        ...cleanState.targets[0], tool_id: "workbuddy", tool_name: "WorkBuddy", target_path: path,
      }] : [] };
      toolStores.tools.set([{
        id: "workbuddy", name: "WorkBuddy", detected: true, rule_sources: [],
        certified_global_rule_target: path,
      }]);
    };
    setTarget("/Users/visual/.workbuddy/user-123-personal/SOUL.md");
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "Injection targets" }));
    expect(await screen.findByText(/user-123-personal\/SOUL.md/)).toBeInTheDocument();
    setTarget("/Users/visual/.workbuddy/user-123-org/SOUL.md");
    expect(await screen.findByText(/user-123-org\/SOUL.md/)).toBeInTheDocument();
    expect(screen.queryByText(/user-123-personal\/SOUL.md/)).not.toBeInTheDocument();
    setTarget("");
    expect(await screen.findByText(/couldn’t confirm the WorkBuddy account/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop syncing" })).not.toBeInTheDocument();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("shows the current WorkBuddy account separately from the selected injection target", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy");
    const root = "/Users/visual/.workbuddy";
    const device = root + "/SOUL.md";
    const personal = root + "/user-123-personal/SOUL.md";
    const enterprise = root + "/user-123-org/SOUL.md";
    const files = [device, personal, enterprise].map(path => ({ label: "Legacy · SOUL.md", path, content: "Text" }));
    const tool = {
      id: "workbuddy", name: "WorkBuddy", detected: true, rule_sources: files,
      certified_global_rule_target: personal,
    };
    toolStores.tools.set([tool]);
    render(RulesModule);
    const group = await screen.findByRole("button", { name: /Current personal account.*1 file/ });
    expect(screen.getByRole("button", { name: /This device.*1 file/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Enterprise · 123-org.*1 file/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "SOUL.md Injection target" })).toHaveAttribute("aria-current", "page");
    expect(rulesApiMocks.readRuleContent).toHaveBeenCalledWith(personal);
    expect(document.querySelector(".file-viewer-title")?.textContent).toBe("SOUL.md");
    await user.click(group);
    expect(screen.queryByRole("button", { name: /Injection target/ })).not.toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "SOUL.md" })).toHaveLength(2);
    toolStores.tools.set([{ ...tool, certified_global_rule_target: enterprise }]);
    expect(await screen.findByRole("button", { name: /Current enterprise account/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "SOUL.md Injection target" })).toHaveAttribute("aria-current", "page");
    expect(rulesApiMocks.readRuleContent).toHaveBeenLastCalledWith(enterprise);
    toolStores.tools.set([{ ...tool, certified_global_rule_target: enterprise, capabilities: [{
      id: "user-configured-global-rule-target", kind: "rule", scope: "global", access: "writable",
      format: "markdown", source_path: device, source_confidence: "user_configured",
    }] }]);
    await user.click(await screen.findByRole("button", { name: /Current enterprise account/ }));
    expect(screen.getByRole("button", { name: "SOUL.md Injection target" })).toBeInTheDocument();
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
  });

  it("pins the current account from the tree when WorkBuddy had a device override", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy");
    const device = "/Users/visual/.workbuddy/SOUL.md";
    const personal = "/Users/visual/.workbuddy/user-123-personal/SOUL.md";
    toolStores.tools.set([{
      id: "workbuddy", name: "WorkBuddy", detected: true, certified_global_rule_target: personal,
      rule_sources: [device, personal].map(path => ({ path, label: "SOUL.md", content: "Text" })),
      capabilities: [
        { id: "global-rule", kind: "rule", scope: "global", access: "writable", format: "markdown",
          source_path: personal, source_confidence: "certified_local_product_behavior" },
        { id: "user-configured-global-rule-target", kind: "rule", scope: "global", access: "writable",
          format: "markdown", source_path: device, source_confidence: "user_configured" },
      ],
    }]);
    render(RulesModule);
    const file = await screen.findByRole("button", { name: "SOUL.md" });
    await fireEvent.contextMenu(file, { clientX: 120, clientY: 150 });
    await user.click(screen.getByRole("button", { name: "Set as Global Rule file" }));
    expect(toolApiMocks.setInjectionTarget).toHaveBeenCalledWith("workbuddy", personal);
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
  });

  it("goes back to the default Global Rule file of a built-in agent only", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy");
    const chosen = "/Users/visual/.workbuddy/SOUL.md";
    const tool = {
      id: "workbuddy", name: "WorkBuddy", detected: true, certified_global_rule_target: "/Users/visual/.workbuddy/user-123-personal/SOUL.md",
      rule_sources: [{ path: chosen, label: "SOUL.md", content: "Text" }],
      capabilities: [{ id: "user-configured-global-rule-target", kind: "rule", scope: "global", access: "writable",
        format: "markdown", source_path: chosen, source_confidence: "user_configured" }],
    };
    toolStores.tools.set([tool]);
    render(RulesModule);
    const open = async () => fireEvent.contextMenu(await screen.findByRole("button", { name: /^SOUL\.md/ }), { clientX: 120, clientY: 150 });
    await open();
    expect(screen.queryByRole("button", { name: "Use the default Global Rule file" })).toBeNull();
    toolStores.tools.set([{ ...tool, folders: [{ default_path: "/Users/visual/.workbuddy" }] }]);
    await open();
    await user.click(await screen.findByRole("button", { name: "Use the default Global Rule file" }));
    expect(toolApiMocks.setInjectionTarget).toHaveBeenCalledWith("workbuddy", "");
  });

  it("keeps another file and an unsaved draft open during WorkBuddy account changes", async () => {
    const user = userEvent.setup();
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy");
    const root = "/Users/visual/.workbuddy";
    const personal = root + "/user-123-personal/SOUL.md";
    const enterprise = root + "/user-123-org/SOUL.md";
    const device = root + "/USER.md";
    const tool = {
      id: "workbuddy", name: "WorkBuddy", detected: true,
      rule_sources: [device, personal, enterprise].map(path => ({ path, label: path, content: "Text" })),
    };
    toolStores.tools.set([{ ...tool, certified_global_rule_target: personal }]);
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "USER.md" }));
    toolStores.tools.set([{ ...tool, certified_global_rule_target: enterprise }]);
    await screen.findByRole("button", { name: /Current enterprise account/ });
    expect(screen.getByRole("button", { name: "USER.md" })).toHaveAttribute("aria-current", "page");
    await user.click(screen.getByRole("button", { name: "SOUL.md Injection target" }));
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "Working draft");
    toolStores.tools.set([{ ...tool, certified_global_rule_target: personal }]);
    await screen.findByRole("button", { name: /Current personal account/ });
    expect(screen.getByRole("button", { name: "SOUL.md" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: "Save changes" })).toBeEnabled();
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
  });

  it("edits the selected WorkBuddy account without changing the device copy", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("workbuddy");
    const root = "/Users/visual/.workbuddy";
    const copies = [
      { label: "USER.md", path: root + "/USER.md", content: "# Device" },
      { label: "user-123-personal · USER.md", path: root + "/user-123-personal/USER.md", content: "# Personal" },
    ];
    toolStores.tools.set([{
      id: "workbuddy", name: "WorkBuddy", detected: true, rule_sources: copies,
      capabilities: copies.map((file, index) => ({
        id: index ? "account-user-123-personal-USER.md" : "user-rule",
        kind: "rule", scope: "global", access: "writable", format: "markdown",
        source_path: file.path, source_confidence: "certified_local_product_behavior",
        action_evidence: ["view", "read", "edit", "save"].map(action => ({ action, supported: true })),
      })),
    }]);
    render(RulesModule);
    expect(await screen.findByText(/couldn’t confirm the WorkBuddy account/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Injection target/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /This device.*1 file/ }));
    await user.click(screen.getByRole("button", { name: "USER.md" }));
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "# Updated");
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("workbuddy", copies[1].path, "# Updated", "# Personal", "rev"));
    expect(rulesApiMocks.writeRule).toHaveBeenCalledTimes(1);
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();
  });

  it("saves an existing TRAE user_rules.md and creates new rules only in user_rules/", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("trae");
    const root = "/Users/visual/.trae";
    const legacy = root + "/user_rules.md";
    rulesApiMocks.readRuleContent.mockImplementation(async (path) => ({ content: path === legacy ? "# Legacy" : "# Active", identity: "file-id" }));
    const folder = root + "/user_rules";
    toolStores.tools.set([{
      id: "trae", name: "TRAE", detected: true,
      rule_sources: [
        { label: "user_rules.md", path: legacy, content: "# Legacy" },
        { label: "active.md", path: folder + "/active.md", content: "# Active" },
      ],
      capabilities: [
        {
          id: "legacy-user-rules", kind: "rule", scope: "global", access: "writable",
          format: "markdown", source_path: legacy, source_confidence: "certified_local_product_behavior",
          action_evidence: ["view", "read", "edit", "save"].map(action => ({ action, supported: true })),
        },
        {
          id: "user-rules", kind: "rule", scope: "global", access: "writable",
          format: "directory", source_path: folder, source_confidence: "certified_local_product_behavior",
          action_evidence: ["view", "read", "create", "edit", "save", "delete"].map(action => ({ action, supported: true })),
        },
      ],
    }]);
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: /^user_rules\.md/ }));
    await waitFor(() => expect(document.querySelector(".file-viewer-title")).toHaveTextContent("user_rules.md"));
    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "# Updated");
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("trae", legacy, "# Updated", "# Legacy", "rev"));
    expect(rulesApiMocks.createRuleFile).not.toHaveBeenCalled();

    await user.click(await screen.findByRole("button", { name: "Create rule file" }));
    const dialog = await screen.findByRole("dialog", { name: "Create rule file" });
    const name = within(dialog).getByRole("textbox", { name: "File name" });
    await user.clear(name);
    await user.type(name, "new.md");
    await user.click(within(dialog).getByRole("button", { name: "Create and edit" }));
    await waitFor(() => expect(rulesApiMocks.createRuleFile).toHaveBeenCalledWith("trae", folder + "/new.md", "", "rev"));
  });

  it("keeps read-only connected rule sources visible but non-createable", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("windsurf");
    toolStores.tools.set([
      {
        id: "windsurf",
        name: "Windsurf",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "global-rules",
            kind: "rule",
            scope: "global",
            access: "read_only",
            format: "markdown",
            source_path: "/windsurf/global_rules.md",
            label: "Global rules",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("No rule files yet")).toBeInTheDocument();
    expect(screen.queryByText("A rule source is connected for this tool, but there are no readable files and the app cannot create one here.")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();

    toolStores.tools.update(([tool]) => [{
      ...tool,
      rule_sources: [{ label: "global_rules.md", path: "/windsurf/global_rules.md", content: "# Rules" }],
    }]);
    await waitFor(() => expect(document.querySelector(".file-viewer-title")).toHaveTextContent("global_rules.md"));
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
  });

  it("lists a global rule file chosen outside the rule folders and lets the user edit it", async () => {
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    const rule = (id, path, confidence) => ({
      id, kind: "rule", scope: "global", access: "writable", format: "markdown", source_path: path,
      source_confidence: confidence,
      action_evidence: ["view", "read", "edit", "save", "inject"].map((action) => ({ action, supported: true })),
    });
    toolStores.tools.set([{
      id: "codex", name: "Codex", detected: true,
      rule_sources: [
        { label: "AGENTS.md", path: "/codex/AGENTS.md", content: "# Default" },
        { label: "Custom Global Rule target", path: "/mine/TEAM.md", content: "# Team" },
      ],
      capabilities: [
        rule("global-rule", "/codex/AGENTS.md", "official_docs"),
        rule("user-configured-global-rule-target", "/mine/TEAM.md", "user_configured"),
      ],
    }]);
    render(RulesModule);
    await fireEvent.click(await screen.findByRole("button", { name: /TEAM\.md.*Injection target/ }));
    expect(await screen.findByRole("button", { name: "Edit" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^AGENTS\.md$/ })).toBeInTheDocument();
  });

  it("does not offer a new file for a chosen global rule file that does not exist yet", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("codex");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        rule_sources: [],
        capabilities: [
          {
            id: "user-configured-global-rule-target",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/CUSTOM.md",
            label: "Custom Global Rule target",
            source_confidence: "user_configured",
            action_evidence: [
              { action: "view", supported: true, evidence: "user override" },
              { action: "save", supported: true, evidence: "user override" },
              { action: "inject", supported: true, evidence: "user override" },
            ],
          },
        ],
      },
    ]);

    render(RulesModule);

    expect(await screen.findByText("No rule source available")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create rule file" })).not.toBeInTheDocument();
  });

  it("does not show custom rules left in old settings", async () => {
    managedRulesStateResponse = cleanState;
    defaultRulesState = [
      defaultRulesState[0],
      {
        id: "rule_custom",
        name: "Custom Alpha",
        content: "custom content",
        inject_to: ["codex"],
      },
    ];
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {
        rule_custom: ["codex"],
      },
    };

    render(RulesModule);

    await waitFor(() => expect(rulesApiMocks.listDefaultRules).toHaveBeenCalled());
    expect(screen.getByRole("button", { name: "Global" })).toHaveClass("active");
    expect(screen.queryByRole("button", { name: "Custom" })).not.toBeInTheDocument();
    expect(screen.queryByText("Custom Alpha")).not.toBeInTheDocument();
    expect(screen.queryByText("Needs update")).not.toBeInTheDocument();
    expect(screen.getByText("Global Rules")).toBeInTheDocument();
  });

  it("uses two-cell Rules navigation and keeps long tool inventories scrollable", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.activeRulesTab.set("tool");
    toolStores.activeToolId.set("openclaw");
    toolStores.tools.set([
      {
        id: "openclaw",
        name: "OpenClaw",
        detected: true,
        rule_sources: Array.from({ length: 16 }, (_, index) => ({
          label: `RULE-${index + 1}.md`,
          path: `/openclaw/workspace-${index % 4}/RULE-${index + 1}.md`,
          group: `workspace-${index % 4}`,
          content: `# Rule ${index + 1}`,
        })),
      },
    ]);

    render(RulesModule);

    expect(await screen.findByRole("button", { name: "Global" })).toBeInTheDocument();
    expect(document.querySelector(".content-tabs")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Custom" })).not.toBeInTheDocument();
    expect(document.querySelectorAll(".content-tabs .content-tab")).toHaveLength(2);
    expect(await screen.findByRole("button", { name: /workspace-0.*4 files/ })).toBeInTheDocument();

    const appCss = readFileSync("src/app.css", "utf8");
    const rulesSource = readFileSync("src/lib/features/rules/components/RulesModule.svelte", "utf8");
    expect(document.querySelector(".management-header-row .content-tabs")).toBeInTheDocument();
    expect(appCss).toContain(".content-tab.active {\n  background: var(--toolbar-pill-selected);");
    expect(rulesSource).toContain("class=\"content-tabs\"");
    expect(rulesSource).toContain("overflow-y: auto;");
    expect(rulesSource).not.toContain("overflow: hidden;\n    padding-bottom: 20px;");
  });

  it("does not expose custom rule creation in the current Rules flow", async () => {
    managedRulesStateResponse = cleanState;
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, rule_sources: [] },
      { id: "cursor", name: "Cursor", detected: true, rule_sources: [] },
      { id: "claude_code", name: "Claude Code", detected: true, rule_sources: [] },
    ]);
    toolStores.managedToolIds.set(["codex", "cursor", "claude_code"]);

    render(RulesModule);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Global" })).toBeInTheDocument();
    });
    expect(screen.queryByRole("button", { name: "Create new custom rule" })).not.toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Rule Name" })).not.toBeInTheDocument();
    expect(rulesApiMocks.saveDefaultRule).not.toHaveBeenCalled();
  });

  it("keeps a single inconsistency banner after saving a global rule", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "next");
    managedRulesStateResponse = driftState;
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(screen.getAllByText("1 agent needs a rule update")).toHaveLength(1);
      expect(screen.getByRole("button", { name: "Inject" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Later" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Skip" })).not.toBeInTheDocument();
      expect(screen.queryByText("Needs update")).not.toBeInTheDocument();
      expect(screen.queryByText("Update state")).not.toBeInTheDocument();
      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    });
  });

  it("uses the same injection preview in a combined pending and drift state", async () => {
    const user = userEvent.setup();
    rulesApiMocks.injectDefaultRules.mockImplementation(() => {
      managedRulesStateResponse = cleanState;
      return Promise.resolve(true);
    });
    render(RulesModule);

    await waitFor(() => {
      expect(screen.getByText("1 agent needs a rule update")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Later" })).not.toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    await user.click(within(modal).getByRole("button", { name: "Inject 1 agent" }));

    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).toHaveBeenCalledWith("codex", "/codex/AGENTS.md", "rev");
      expect(rulesApiMocks.syncManagedRuleTargets).not.toHaveBeenCalled();
    });
  });

  it("shows removal effects only after opting in and resets the choice on cancel", async () => {
    const user = userEvent.setup();
    locale.set("zh");
    managedRulesStateResponse = cleanState;
    rulesApiMocks.previewRuleChange.mockResolvedValue({
      revision: "reviewed",
      warnings: [],
      empties_file: true,
    });
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "注入目标" }));
    await user.click(await screen.findByRole("button", { name: "停止同步" }));
    const dialog = await screen.findByRole("dialog", { name: "停止向 Codex 同步全局规则？" });
    expect(dialog).toHaveClass("modal");
    expect(dialog.querySelector(".modal-body")).toHaveTextContent("/codex/AGENTS.md");
    expect(within(dialog).getByRole("radio", { name: "保留已注入的规则" })).toBeChecked();
    expect(dialog).not.toHaveTextContent("移除后文件将为空");
    await user.click(within(dialog).getByRole("radio", { name: "移除已注入的规则" }));
    expect(dialog).toHaveTextContent("移除后文件将为空");
    expect(dialog).not.toHaveTextContent("加载方式");
    expect(within(dialog).getByRole("button", { name: "停止同步并移除规则" })).toHaveClass("btn-danger");
    await user.keyboard("{Escape}");
    expect(rulesApiMocks.leaveRuleManagementTargets).not.toHaveBeenCalled();
    const list = await screen.findByRole("dialog", { name: "注入目标" });
    await user.click(within(list).getByRole("button", { name: "停止同步" }));
    expect(screen.getByRole("radio", { name: "保留已注入的规则" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "移除已注入的规则" }));
    await user.click(screen.getByRole("button", { name: "停止同步并移除规则" }));
    expect(rulesApiMocks.leaveRuleManagementTargets).toHaveBeenCalledTimes(1);
    expect(rulesApiMocks.leaveRuleManagementTargets).toHaveBeenCalledWith("common_rule", ["codex"],
      { removeManagedBlock: true, expectedPath: "/codex/AGENTS.md", revision: "reviewed" });
  });

  it("can join sync without injecting rules or changing a tool file", async () => {
    const user = userEvent.setup();
    locale.set("zh");
    managedRulesStateResponse = { ...cleanState, targets: [{ ...cleanState.targets[0], classification: "unmanaged", issue: undefined }] };
    rulesApiMocks.adoptRuleManagementTargets.mockResolvedValueOnce({ failed: [] });
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "注入目标" }));
    await user.click(await screen.findByRole("button", { name: "加入同步" }));
    expect(rulesApiMocks.adoptRuleManagementTargets).toHaveBeenCalledWith("common_rule", ["codex"]);
    expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
    expect(rulesApiMocks.writeRule).not.toHaveBeenCalled();
  });

  it("keeps a shared block when stopping sync from the global target list", async () => {
    const user = userEvent.setup();
    managedRulesStateResponse = cleanState;
    rulesApiMocks.previewRuleChange.mockResolvedValueOnce({
      revision: "shared", warnings: ["shared"], blocked: "shared_block", tools: ["codex", "pi-agent"],
    });
    render(RulesModule);
    await user.click(await screen.findByRole("button", { name: "Injection targets" }));
    await user.click(await screen.findByRole("button", { name: "Stop syncing" }));
    expect(await screen.findByText(/codex, pi-agent/)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Remove the injected rules" })).toBeDisabled();
    expect(screen.getByRole("radio", { name: "Keep the injected rules" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Stop syncing" }));
    expect(rulesApiMocks.leaveRuleManagementTargets).toHaveBeenCalledWith("common_rule", ["codex"],
      { removeManagedBlock: false, expectedPath: "/codex/AGENTS.md", revision: "shared" });
  });

  it("shows non-writable targets as exceptions in the injection preview", async () => {
    const user = userEvent.setup();
    baselineState = {
      common_rule: defaultRuleFingerprint(defaultRulesState[0]),
      custom_rules: {},
      custom_rule_pending_targets: {},
    };
    managedRulesStateResponse = {
      ...driftState,
      targets: [{ ...driftState.targets[0], can_write: false, issue: "exception", reason: "read_only_target" }],
    };

    render(RulesModule);

    await user.click(await screen.findByRole("button", { name: "Inject" }));
    const modal = (await screen.findByText("Inject Rules")).closest(".modal");
    expect(screen.getByText("Cannot inject 1 agent")).toBeInTheDocument();
    expect(screen.getByText("Cannot write")).toBeInTheDocument();
    expect(within(modal).getByText("/codex/AGENTS.md")).not.toHaveAttribute("title");
    const injectButton = within(modal).getByRole("button", { name: "Inject" });
    expect(injectButton).not.toBeDisabled();
    await user.click(injectButton);
    await waitFor(() => {
      expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
      expect(screen.getByText("No injectable targets this round; exceptions hidden until the next change")).toBeInTheDocument();
    });
    expect(screen.queryByRole("button", { name: "Stop syncing" })).not.toBeInTheDocument();
  });

  describe("members of an agent", () => {
    const soul = "/home/.hermes/profiles/coder/SOUL.md";
    const place = (id, path) => ({
      id, name: id, detected: true, rule_sources: [{ label: "SOUL.md", path, content: "be brief" }],
      capabilities: [{ id: "soul", kind: "rule", scope: "global", access: "writable", format: "markdown", source_path: path,
        action_evidence: ["view", "save", "create", "inject"].map((action) => ({ action, supported: true })) }],
    });
    const memberState = (more = {}) => ({ tool_id: "hermes-agent:coder", agent: "hermes-agent", name: "coder", target_path: soul, chosen: false, with_agent: false, has_managed_block: false, ...more });
    beforeEach(() => {
      toolStores.tools.set([{ ...place("hermes-agent", "/home/.hermes/SOUL.md"), name: "Hermes Agent", members: [
        { address: "hermes-agent", name: "", root: "/home/.hermes", is_agent: true, is_default: true, own_settings: true, tool: null },
        { address: "hermes-agent:coder", name: "coder", root: "/home/.hermes/profiles/coder", own_settings: true, tool: place("hermes-agent:coder", soul) },
      ] }]);
      toolStores.activeToolId.set("hermes-agent");
    });

    it("saves the file of a member in the name of that member", async () => {
      const user = userEvent.setup();
      toolStores.activeRulesTab.set("tool");
      rulesApiMocks.readRuleContent.mockResolvedValue({ content: "be brief", identity: "same" });
      rulesApiMocks.previewRuleChange.mockResolvedValue({ revision: "r", identity: "same", warnings: [], tools: ["hermes-agent:coder"] });
      rulesApiMocks.writeRule.mockResolvedValue("next");
      render(RulesModule);
      await user.click((await screen.findAllByRole("button", { name: /SOUL\.md/ }))[1]);
      await user.click(await screen.findByRole("button", { name: "Edit" }));
      await replaceSourceEditorText(user, "be kind");
      await user.click(screen.getByRole("button", { name: "Save changes" }));
      await waitFor(() => expect(rulesApiMocks.writeRule).toHaveBeenCalledWith("hermes-agent:coder", soul, "be kind", "be brief", "r"));
    });

    it("lets a member join, and removes rules it was left with only after a confirmation", async () => {
      const user = userEvent.setup();
      managedRulesStateResponse = { ...cleanState, targets: [], members: [memberState({ has_managed_block: true })] };
      rulesApiMocks.adoptRuleManagementTargets.mockResolvedValueOnce({ failed: [] });
      rulesApiMocks.previewRuleChange.mockResolvedValue({ revision: "r", warnings: [], tools: ["hermes-agent:coder"] });
      rulesApiMocks.leaveRuleManagementTargets.mockResolvedValue({ failed: [], state: managedRulesStateResponse });
      render(RulesModule);
      await user.click(await screen.findByRole("button", { name: "Injection targets" }));
      expect(screen.getByText(/no longer updated/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Remove rules" }));
      expect(await screen.findByText("Remove the synced rules from Hermes Agent · coder?")).toBeInTheDocument();
      expect(rulesApiMocks.leaveRuleManagementTargets).not.toHaveBeenCalled();
      await user.click(screen.getAllByRole("button", { name: "Remove rules" }).find((button) => !button.closest(".target-row")));
      await waitFor(() => expect(rulesApiMocks.leaveRuleManagementTargets).toHaveBeenCalledWith("common_rule", ["hermes-agent:coder"],
        { removeManagedBlock: true, revision: "r", expectedPath: soul }));

      await user.click(await screen.findByRole("button", { name: "Injection targets" }));
      const row = screen.getByText("coder").closest(".target-row");
      await user.click(within(row).getByRole("button", { name: "Join sync" }));
      expect(rulesApiMocks.adoptRuleManagementTargets).toHaveBeenCalledWith("common_rule", ["hermes-agent:coder"]);
      expect(rulesApiMocks.injectDefaultRules).not.toHaveBeenCalled();
    });

    it("offers nothing where the file follows the agent or cannot be written", async () => {
      const user = userEvent.setup();
      managedRulesStateResponse = { ...cleanState, targets: [], members: [
        memberState({ with_agent: true, has_managed_block: true }),
        memberState({ tool_id: "hermes-agent:linked", name: "linked", obstacle: "rule_unsafe_path" }),
      ] };
      render(RulesModule);
      await user.click(await screen.findByRole("button", { name: "Injection targets" }));
      for (const name of ["coder", "linked"]) expect(within(screen.getByText(name).closest(".target-row")).queryByRole("button")).toBeNull();
      expect(screen.getByText(/Synced with the agent/)).toBeInTheDocument();
    });
  });
});
