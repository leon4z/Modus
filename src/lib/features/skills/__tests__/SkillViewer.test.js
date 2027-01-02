// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const apiMocks = vi.hoisted(() => ({
  readSkillContent: vi.fn(),
  listSkillFiles: vi.fn(),
  createSkillEntry: vi.fn(),
  changeSkillEntry: vi.fn(),
  readSkillFile: vi.fn(),
  writeSkillFile: vi.fn(),
  translateMarkdown: vi.fn(),
  scanSkillInventory: vi.fn(),
  scanSkillInventoryEntry: vi.fn(),
  previewInstall: vi.fn(),
  executeInstall: vi.fn(),
  previewCopySkillToTool: vi.fn(),
  executeCopySkillToTool: vi.fn(),
  previewRenameSkillSource: vi.fn(),
  executeRenameSkillSource: vi.fn(),
  previewUninstall: vi.fn(),
  executeUninstall: vi.fn(),
  previewDeleteFromTool: vi.fn(),
  executeDeleteFromTool: vi.fn(),
  previewCleanupDuplicateSkillSources: vi.fn(),
  executeCleanupDuplicateSkillSources: vi.fn(),
  changeSharedSource: vi.fn(),
  diffSkillText: vi.fn(),
}));

const loggingApiMocks = vi.hoisted(() => ({
  writeSkillPerformanceLog: vi.fn(),
  writeModulePerformanceLog: vi.fn(),
}));

const openFileMocks = vi.hoisted(() => ({ revealInFinder: vi.fn(), openInTextEditor: vi.fn() }));

vi.mock("$lib/shared/api/openFile.js", () => openFileMocks);
vi.mock("$lib/features/skills/api/skills.js", () => apiMocks);
vi.mock("$lib/features/rules/index.js", () => ({ diffRules: vi.fn() }));
vi.mock("$lib/shared/logging/api.js", () => loggingApiMocks);
vi.mock("$lib/features/settings/index.js", async (importOriginal) => {
  const original = await importOriginal();
  const { writable } = await vi.importActual("svelte/store");
  const defaultState = {
    enabled: true,
    mode: "ai",
    provider: "openai-compatible",
    baseUrl: "https://api.openai.com/v1",
    model: "model-a",
    apiKeyConfigured: true,
  };
  const translationProviderState = writable(defaultState);
  return {
    ...original,
    translationProviderState,
    refreshTranslationProviderState: vi.fn(async () => defaultState),
    setTranslationProviderState: vi.fn((next) => {
      translationProviderState.set({ ...defaultState, ...(next || {}) });
      return { ...defaultState, ...(next || {}) };
    }),
  };
});

import SkillViewer from "$lib/features/skills/components/SkillViewer.svelte";
import { translationProviderState } from "$lib/features/settings/index.js";
import { invalidateSkillInventory } from "$lib/features/skills/queries/skillInventoryQuery.js";
import { managedToolIds, tools } from "$lib/features/tools/index.js";
import { setModulePerformanceDiagnosticsEnabledState } from "$lib/shared/diagnostics/modulePerformance.js";
import { locale } from "$lib/shared/i18n/index.js";

function skillCapability(tool, access = "writable") {
  return {
    id: "tool-skills",
    kind: "skill",
    scope: "tool",
    access,
    format: "skill_directory",
    source_path: tool?.skills_dir || "",
    label: `${tool?.name || tool?.id || "Tool"} Skills`,
  };
}

function skillCapabilityWithActions(tool, actions) {
  return {
    ...skillCapability(tool, "writable"),
    action_evidence: actions.map((action) => ({
      action,
      supported: true,
      evidence: "verified",
    })),
  };
}

function setToolsForTest(nextTools) {
  tools.set(
    nextTools.map((tool) => ({
      ...tool,
      capabilities: Array.isArray(tool.capabilities) ? tool.capabilities : [skillCapability(tool)],
    }))
  );
  managedToolIds.set(nextTools.filter((tool) => tool.detected).map((tool) => tool.id));
}

/** @param {Record<string, string>} roots */
function clientRoots(roots) {
  return Object.entries(roots).map(([id, source_path]) =>
    ({ id, kind: "skill", scope: "tool", access: "writable", format: "skill_directory", source_path }));
}

function createSkill(overrides = {}) {
  return {
    name: "demo-skill",
    display_name: "Demo Skill",
    path: "/Users/leon/.codex/skills/demo-skill",
    installed_in: [],
    tool_statuses: [],
    ...overrides,
  };
}

function createDeferred() {
  /** @type {(value: any) => void} */
  let resolve;
  /** @type {(reason?: any) => void} */
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function expectedLocalDateTime(value) {
  const date = new Date(value);
  const pad = (part) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

const noSharedInstallWarning = "当前技能没有共享目录来源，无法链接。";
const noDeployTargetWarning = "该智能体没有可部署的技能目录，无法链接共享目录。";

describe("SkillViewer local-source behavior", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    invalidateSkillInventory();
    locale.set("zh");
    translationProviderState.set({
      enabled: true,
      mode: "ai",
      provider: "openai-compatible",
      baseUrl: "https://api.openai.com/v1",
      model: "model-a",
      apiKeyConfigured: true,
    });
    setModulePerformanceDiagnosticsEnabledState(false);
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
    ]);
    apiMocks.listSkillFiles.mockResolvedValue([]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.readSkillFile.mockResolvedValue("# Demo");
    apiMocks.writeSkillFile.mockResolvedValue(undefined);
    apiMocks.translateMarkdown.mockResolvedValue({ content: "# 演示", targetLanguage: "zh-CN" });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [] });
    apiMocks.scanSkillInventoryEntry.mockImplementation(async (skillName) => {
      const inventory = await apiMocks.scanSkillInventory();
      return (inventory?.skills || []).find((item) => item.name === skillName) || createSkill({ name: skillName });
    });
    apiMocks.previewInstall.mockResolvedValue({});
    apiMocks.executeInstall.mockResolvedValue({});
    apiMocks.previewCopySkillToTool.mockResolvedValue({});
    apiMocks.executeCopySkillToTool.mockResolvedValue({});
    apiMocks.previewUninstall.mockResolvedValue({});
    apiMocks.executeUninstall.mockResolvedValue({});
    apiMocks.previewDeleteFromTool.mockResolvedValue({});
    apiMocks.executeDeleteFromTool.mockResolvedValue({});
    apiMocks.previewCleanupDuplicateSkillSources.mockResolvedValue({});
    apiMocks.executeCleanupDuplicateSkillSources.mockResolvedValue({});
    loggingApiMocks.writeSkillPerformanceLog.mockResolvedValue(undefined);
    loggingApiMocks.writeModulePerformanceLog.mockResolvedValue(undefined);
  });

  afterEach(() => {
    setModulePerformanceDiagnosticsEnabledState(false);
    cleanup();
    setToolsForTest([]);
    managedToolIds.set([]);
  });

  it("shows markdown translation action between read/source controls and edit", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    const translateButton = await screen.findByRole("button", { name: "译为中文" });
    const sourceButton = screen.getByRole("button", { name: "源码" });
    const editButton = screen.getByRole("button", { name: "编辑" });

    expect(translateButton.textContent?.trim()).toBe("");
    expect(sourceButton.compareDocumentPosition(translateButton) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(translateButton.compareDocumentPosition(editButton) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("translates a Chinese document into English with one click", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# 演示" });
    apiMocks.translateMarkdown.mockResolvedValue({ content: "# Demo", targetLanguage: "en" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    await fireEvent.click(await screen.findByRole("button", { name: "译为英文" }));

    expect(apiMocks.translateMarkdown).toHaveBeenCalledWith("# 演示", "en", "ai");
    expect(await screen.findByRole("heading", { name: "Demo" })).toBeInTheDocument();
  });

  it("renders markdown translation as a cached read-only view without changing the file title", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.translateMarkdown.mockResolvedValue({ content: "# 演示\n\n翻译内容", targetLanguage: "zh-CN" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    await fireEvent.click(await screen.findByRole("button", { name: "译为中文" }));

    await waitFor(() => {
      expect(apiMocks.translateMarkdown).toHaveBeenCalledWith("# Demo", "zh-CN", "ai");
    });
    expect((await screen.findAllByText("SKILL.md")).length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("~/.codex/skills/demo-skill/SKILL.md")).toBeInTheDocument();
    expect(screen.queryByText("SKILL.zh-CN.translation.md")).not.toBeInTheDocument();
    expect(screen.queryByText("临时")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "翻译 Markdown" })).toHaveClass("translation-toolbar-btn--active");
    expect(screen.getByRole("button", { name: /返回原文/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "编辑" })).not.toBeInTheDocument();
    expect(apiMocks.writeSkillFile).not.toHaveBeenCalled();
  });

  it("shows the translated description above the body and returns to the original without writing", async () => {
    const source = "---\nname: demo-skill\ndescription: >-\n  Create a design\n  for a website.\nlicense: MIT\n---\n\n# Design";
    const content = source.replace("Create a design\n  for a website.", "为网站创建设计。").replace("# Design", "# 设计");
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: source });
    apiMocks.translateMarkdown.mockResolvedValue({ content, targetLanguage: "zh-CN" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    await fireEvent.click(await screen.findByRole("button", { name: "译为中文" }));
    const header = await screen.findByText(/为网站创建设计。/, { selector: "pre code" });
    expect(header).toHaveTextContent("name: demo-skill description: >- 为网站创建设计。 license: MIT");
    expect(screen.getByRole("heading", { name: "设计" })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /返回原文/ }));
    expect(await screen.findByText(/Create a design for a website/, { selector: "pre code" })).toBeInTheDocument();
    expect(apiMocks.writeSkillFile).not.toHaveBeenCalled();
  });

  it("sends the document only to the saved online recipients", async () => {
    const online = { strategy: "smart", services: ["bilibili", "microsoft"] };
    translationProviderState.set({ enabled: true, mode: "free-online", online });
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.translateMarkdown.mockResolvedValue({ content: "# 示例", targetLanguage: "zh-CN" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });
    await fireEvent.click(await screen.findByRole("button", { name: "译为中文" }));
    expect(apiMocks.translateMarkdown).toHaveBeenCalledWith("# Demo", "zh-CN", "free-online", online);
  });

  it("discards stale replies after disabling", async () => {
    const response = createDeferred();
    apiMocks.translateMarkdown.mockReturnValueOnce(response.promise);
    translationProviderState.set({enabled: true, mode: "system"});
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });
    await fireEvent.click(await screen.findByRole("button", {name: "译为中文"}));
    expect(apiMocks.translateMarkdown).toHaveBeenCalledWith("# Demo", "zh-CN", "system");
    const busy = await screen.findByRole("button", {name: "翻译中…"});
    expect(busy).toBeDisabled();
    expect(busy).toHaveAttribute("aria-busy", "true");
    expect(busy).toHaveClass("translation-toolbar-btn--busy");
    translationProviderState.set({enabled: false, mode: "system"});
    await waitFor(() => expect(screen.queryByText("翻译中…")).not.toBeInTheDocument());
    response.resolve({content: "错误的旧回复", targetLanguage: "zh-CN"});
    await response.promise;
    expect(screen.queryByText("返回原文")).not.toBeInTheDocument();
  });

  it("explains a failed translation above the document and retries the same language", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.translateMarkdown.mockRejectedValueOnce("translation provider request failed");
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });
    const translate = async () => {
      await fireEvent.click(await screen.findByRole("button", { name: "译为中文" }));
    };

    await translate();
    expect(await screen.findByRole("alert")).toHaveTextContent("连不上翻译服务");
    expect(screen.queryByText(/provider request failed/)).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Demo" })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    apiMocks.translateMarkdown.mockRejectedValueOnce("translation provider returned HTTP 429");
    await translate();
    expect(await screen.findByRole("alert")).toHaveTextContent("额度已用完");
    apiMocks.translateMarkdown.mockResolvedValue({ content: "# 你好", targetLanguage: "zh-CN" });
    await fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByRole("heading", { name: "你好" })).toBeInTheDocument();
    expect(apiMocks.translateMarkdown.mock.lastCall?.[1]).toBe("zh-CN");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("hides markdown translation action for non-markdown files", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "notes.txt", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({});
    apiMocks.readSkillFile.mockResolvedValue("plain text");
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    await waitFor(() => {
      expect(screen.getAllByText("notes.txt").length).toBeGreaterThan(0);
    });

    expect(screen.queryByRole("button", { name: "翻译 Markdown" })).not.toBeInTheDocument();
  });

  it("hides markdown translation action when translation provider is disabled", async () => {
    translationProviderState.set({
      enabled: false,
      provider: "openai-compatible",
      baseUrl: "https://api.openai.com/v1",
      model: "model-a",
      apiKeyConfigured: true,
    });
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    await screen.findByRole("button", { name: "编辑" });

    expect(screen.queryByRole("button", { name: "翻译 Markdown" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "编辑" })).toBeInTheDocument();
  });

  it("stays inert when no Skill is selected", async () => {
    const { container } = render(SkillViewer, {
      skill: null,
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await Promise.resolve();

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(apiMocks.listSkillFiles).not.toHaveBeenCalled();
    expect(apiMocks.readSkillContent).not.toHaveBeenCalled();
    expect(apiMocks.readSkillFile).not.toHaveBeenCalled();
  });

  it("renders Skill detail as an inset bounded dialog", async () => {
    const { container } = render(SkillViewer, {
      skill: createSkill(),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByRole("dialog")).toHaveClass("viewer-modal");

    const source = readFileSync("src/lib/features/skills/components/SkillViewer.svelte", "utf8");
    expect(source).toContain("width: min(1120px, calc(100vw - 96px));");
    expect(source).toContain("height: min(860px, calc(100vh - 72px));");
    expect(source).toContain("max-height: calc(100vh - 72px);");
    expect(source).toContain("border-radius: var(--radius-window);");
    expect(source).toContain("height: 76px;");
    expect(source).not.toContain("height: 116px;");
    expect(source).not.toContain("height: 100vh;");

    const sourceRead = readFileSync("src/lib/shared/components/SourceReadModeToggle.svelte", "utf8");
    expect(sourceRead).toContain("border-radius: var(--segmented-track-radius);");
    expect(sourceRead).toContain("padding: var(--segmented-track-padding);");
    expect(sourceRead).toContain("border: none;");
    expect(sourceRead).toContain("border-radius: var(--segmented-item-radius);");
    expect(sourceRead).toContain("background: var(--toolbar-pill-selected);");
    expect(sourceRead).not.toContain("$lib/shared/components/Tooltip.svelte");
    expect(sourceRead).not.toContain("<Tooltip");
    expect(sourceRead).not.toContain("border-color: var(--toolbar-control-border-active);");
  });

  it("keeps compact Skill detail header controls visible with a long title", async () => {
    render(SkillViewer, {
      skill: createSkill({
        display_name: "A very long Skill name that should truncate without covering tabs or close controls",
        installed_in: [{ tool_id: "codex", mode: "copy", path: "/tmp/codex-skills/demo-skill" }],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("A very long Skill name that should truncate without covering tabs or close controls")).toBeInTheDocument();
    expect(screen.getByText("可用 1/2")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "内容" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "管理" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "关闭 (Esc)" })).toBeInTheDocument();

    const source = readFileSync("src/lib/features/skills/components/SkillViewer.svelte", "utf8");
    expect(source).toContain("text-overflow: ellipsis;");
    expect(source).toContain("white-space: nowrap;");
  });

  it("hides redundant file navigation for one-file Skills", async () => {
    render(SkillViewer, {
      skill: createSkill(),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("Demo")).toBeInTheDocument();
    expect(document.querySelector(".file-workspace-nav")).toBeNull();
    expect(document.querySelector(".file-viewer-shell")).toHaveClass("variant-single-file");
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("~/.codex/skills/demo-skill/SKILL.md");
    expect(document.querySelector(".file-viewer-subtitle")).not.toHaveAttribute("title");
    expect(await screen.findByText("Demo")).toBeInTheDocument();
  });

  it("creates a folder from a single-file skill and edits a file in that folder", async () => {
    const user = userEvent.setup();
    const skill = createSkill();
    const files = [{relative_path: "SKILL.md", is_dir: false}];
    apiMocks.listSkillFiles.mockImplementation(async () => [...files]);
    apiMocks.createSkillEntry.mockImplementation(async (_, relative_path, is_dir) => {
      files.push({relative_path, is_dir});
    });
    apiMocks.readSkillFile.mockResolvedValue("");
    render(SkillViewer, {skill});
    await user.click(await screen.findByRole("button", {name:"展开文件树"}));
    const tree = within(document.querySelector(".file-workspace-nav"));
    await user.click(tree.getByRole("button", {name:"新建文件夹"}));
    expect(tree.getByPlaceholderText("请输入文件夹名")).toHaveFocus();
    await user.keyboard("notes{Enter}");
    await tree.findByRole("button", {name:"notes"});
    expect(apiMocks.createSkillEntry).toHaveBeenCalledWith(skill.path, "notes", true);
    await user.click(tree.getByRole("button", {name:"新建文件"}));
    expect(tree.getByPlaceholderText("请输入文件名")).toHaveFocus();
    await user.keyboard("idea.md{Enter}");
    expect(await screen.findByText("编辑中")).toBeVisible();
    expect(apiMocks.createSkillEntry).toHaveBeenCalledWith(skill.path, "notes/idea.md", false);
    expect(tree.getByRole("button", {name:"idea.md"})).toHaveAttribute("aria-current", "page");
  });

  it("validates names in the tree and cancels without closing or writing", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    apiMocks.listSkillFiles.mockResolvedValue([{relative_path:"docs",is_dir:true},{relative_path:"docs/guide.md",is_dir:false}]);
    render(SkillViewer, {skill:createSkill(), onClose});
    await user.click(await screen.findByRole("button", {name:"docs"}));
    const create = screen.getByRole("button", {name:"新建文件"});
    await user.click(create);
    await user.keyboard("guide.md{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("已有同名");
    await user.clear(screen.getByPlaceholderText("请输入文件名"));
    await user.keyboard("../bad{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("路径分隔符");
    await user.keyboard("{Escape}");
    expect(screen.queryByPlaceholderText("请输入文件名")).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    await user.click(create);
    await user.click(document.querySelector(".file-workspace-nav__list"));
    expect(screen.queryByPlaceholderText("请输入文件名")).toBeNull();
    expect(apiMocks.createSkillEntry).not.toHaveBeenCalled();
  });

  it("protects SKILL.md and confirms moving shared folders to Trash", async () => {
    const user = userEvent.setup();
    const skill = createSkill({path:"/Users/leon/.agents/skills/demo-skill"});
    apiMocks.listSkillFiles.mockResolvedValue([{relative_path:"SKILL.md",is_dir:false},
      {relative_path:"docs",is_dir:true},{relative_path:"docs/guide.md",is_dir:false}]);
    openFileMocks.revealInFinder.mockResolvedValue(undefined);
    render(SkillViewer, {skill});
    const folder = await screen.findByRole("button", {name:"docs"});
    const tree = within(document.querySelector(".file-workspace-nav"));
    await fireEvent.contextMenu(tree.getByRole("button",{name:"SKILL.md"}));
    expect(screen.queryByText("移到废纸篓")).toBeNull();
    expect(screen.queryByText("重命名")).toBeNull();
    await user.click(screen.getByText("在 Finder 中显示"));
    expect(openFileMocks.revealInFinder).toHaveBeenCalledWith(skill.path + "/SKILL.md");
    await fireEvent.contextMenu(folder);
    await user.click(screen.getByText("移到废纸篓"));
    expect(await screen.findByText(/文件夹及其全部内容/)).toHaveTextContent("共享来源");
    await user.click(within(document.querySelector(".confirm-dialog")).getByText("取消"));
    expect(apiMocks.changeSkillEntry).not.toHaveBeenCalled();
    await fireEvent.contextMenu(folder);
    await user.click(screen.getByText("移到废纸篓"));
    await user.click(await screen.findByRole("button",{name:"移到废纸篓"}));
    expect(apiMocks.changeSkillEntry).toHaveBeenCalledWith(skill.path,"docs",{trash:{folder:true}});
  });

  it("creates inside the right-clicked directory and tracks a renamed file", async () => {
    const user = userEvent.setup();
    const skill = createSkill();
    const file = {relative_path:"docs/guide.md",is_dir:false};
    apiMocks.listSkillFiles.mockImplementation(async () => [{relative_path:"docs",is_dir:true},{...file}]);
    apiMocks.changeSkillEntry.mockImplementation(async () => { file.relative_path = "docs/readme.md"; });
    apiMocks.readSkillFile.mockResolvedValue("guide");
    render(SkillViewer, {skill});
    await fireEvent.contextMenu(await screen.findByRole("button",{name:"docs"}));
    await user.click(within(document.querySelector(".tree-menu")).getByText("新建文件"));
    await user.keyboard("guide.md{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("已有同名");
    await user.keyboard("{Escape}");
    const guide = screen.getByRole("button",{name:"guide.md"});
    await user.click(guide);
    await fireEvent.contextMenu(guide);
    await user.click(screen.getByText("重命名"));
    await user.keyboard("{Escape}");
    const current = screen.getByRole("button",{name:"guide.md"});
    expect(current).toHaveAttribute("aria-current","page");
    await fireEvent.contextMenu(current);
    await user.click(screen.getByText("重命名"));
    await user.keyboard("readme.md{Enter}");
    expect(apiMocks.changeSkillEntry).toHaveBeenCalledWith(skill.path,"docs/guide.md",{rename:"readme.md"});
    expect(await screen.findByRole("button",{name:"readme.md"})).toHaveAttribute("aria-current","page");
  });

  it("resizes the Skill file tree without leaving the file workspace", async () => {
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "guide.md", is_dir: false }]);
    render(SkillViewer, {
      skill: createSkill(),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    const resizeHandle = await screen.findByRole("separator", { name: "拖动调整文件树宽度" });
    const navigation = document.querySelector(".file-viewer-navigation");
    expect(navigation?.getAttribute("style")).toContain("220px");
    expect(getComputedStyle(resizeHandle).borderLeftStyle).toBe("none");
    expect(getComputedStyle(resizeHandle).backgroundColor).toBe("rgba(0, 0, 0, 0)");

    await fireEvent.pointerDown(resizeHandle, { clientX: 100 });
    await fireEvent.pointerMove(window, { clientX: 160 });
    await fireEvent.pointerUp(window, { clientX: 160 });

    expect(navigation?.getAttribute("style")).toContain("280px");
    expect(getComputedStyle(resizeHandle).borderLeftStyle).toBe("none");
    expect(getComputedStyle(resizeHandle).backgroundColor).toBe("rgba(0, 0, 0, 0)");
    expect(await screen.findByRole("button", { name: "SKILL.md" })).toBeInTheDocument();
  });

  it("collapses and restores the Skill file tree from the file boundary", async () => {
    const user = userEvent.setup();
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "guide.md", is_dir: false }]);
    render(SkillViewer, {
      skill: createSkill(),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByRole("button", { name: "SKILL.md" })).toBeInTheDocument();
    expect(document.querySelector(".file-viewer-identity .file-viewer-navigation-boundary-toggle")).toBeNull();

    await user.click(screen.getByRole("button", { name: "收起文件树" }));

    expect(document.querySelector(".file-workspace-nav")).toBeNull();
    expect(document.querySelector(".file-viewer-shell")).toHaveClass("navigation-collapsed");
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("~/.codex/skills/demo-skill/SKILL.md");

    await user.click(screen.getByRole("button", { name: "展开文件树" }));

    expect(document.querySelector(".file-workspace-nav")).not.toBeNull();
    expect(await screen.findByRole("button", { name: "SKILL.md" })).toBeInTheDocument();
  });

  it("shows state feedback without file navigation when a Skill has no displayable files", async () => {
    apiMocks.readSkillContent.mockResolvedValue({});
    apiMocks.listSkillFiles.mockResolvedValue([]);

    render(SkillViewer, {
      skill: createSkill(),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await waitFor(() => {
      expect(screen.getAllByText("暂无可读文件").length).toBeGreaterThan(0);
    });
    expect(screen.getByText("这个技能没有应用可显示的文件内容。")).toBeInTheDocument();
    expect(document.querySelector(".file-workspace-nav")).toBeNull();
    expect(screen.queryByRole("separator", { name: "拖动调整文件树宽度" })).not.toBeInTheDocument();
    expect(document.querySelector(".file-viewer-shell")).toHaveClass("variant-single-file");
    expect(screen.queryByRole("button", { name: "编辑" })).not.toBeInTheDocument();
  });

  it("clears prior Skill content and source actions after switching to a Skill without a valid source", async () => {
    const user = userEvent.setup();
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Source" });

    const sourceSkill = createSkill({
      name: "source-skill",
      display_name: "Source Skill",
      path: "/shared/source-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/shared/source-skill",
          path_origin: "generic",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    const detachedSkill = createSkill({
      name: "detached-skill",
      display_name: "Detached Skill",
      path: "",
      tool_statuses: [],
    });

    const { rerender } = render(SkillViewer, {
      skill: sourceSkill,
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("Source")).toBeInTheDocument();
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("/shared/source-skill/SKILL.md");

    await rerender({
      skill: detachedSkill,
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await waitFor(() => {
      expect(screen.getByText("暂无可读文件")).toBeInTheDocument();
    });
    expect(screen.queryByText("Source")).not.toBeInTheDocument();
    expect(document.querySelector(".file-viewer-subtitle")?.textContent || "").not.toContain("/shared/source-skill/SKILL.md");

    await user.click(screen.getByRole("button", { name: "管理" }));
    expect(document.querySelector(".tool-status-item .btn-action-install")).toBeNull();
    expect(screen.queryByRole("button", { name: "从其他智能体复制" })).not.toBeInTheDocument();
  });

  it("ignores late inventory responses from the previously opened Skill", async () => {
    const user = userEvent.setup();
    const pendingInventory = createDeferred();
    apiMocks.scanSkillInventory.mockReturnValue(pendingInventory.promise);
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Source" });

    const sourceSkill = createSkill({
      name: "source-skill",
      display_name: "Source Skill",
      path: "/shared/source-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/shared/source-skill",
          path_origin: "generic",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    const detachedSkill = createSkill({
      name: "detached-skill",
      display_name: "Detached Skill",
      path: "",
      tool_statuses: [],
    });

    const { rerender } = render(SkillViewer, {
      skill: sourceSkill,
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("Source")).toBeInTheDocument();
    await rerender({
      skill: detachedSkill,
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    pendingInventory.resolve({
      skills: [
        {
          name: "source-skill",
          toolStatuses: sourceSkill.tool_statuses,
        },
      ],
    });

    await waitFor(() => {
      expect(apiMocks.scanSkillInventory).toHaveBeenCalledTimes(1);
    });
    await user.click(screen.getByRole("button", { name: "管理" }));

    expect(document.querySelector(".tool-status-item .btn-action-install")).toBeNull();
    expect(screen.queryByRole("button", { name: "从其他智能体复制" })).not.toBeInTheDocument();
  });

  it("has a row for each member, and changes none that only borrows a folder", async () => {
    const user = userEvent.setup();
    const member = (id, linked = false) => ({ address: `hermes-agent:${id}`, name: id, is_agent: false, linked,
      tool: { id: `hermes-agent:${id}`, name: `Hermes Agent · ${id}`, detected: true, skills_dir: `/h/${id}/skills`,
        capabilities: [skillCapabilityWithActions({ id: "hermes-agent", skills_dir: `/h/${id}/skills` }, ["view", "read", "install", "copy", "delete", "uninstall"])] } });
    setToolsForTest([{ id: "hermes-agent", name: "Hermes Agent", detected: true, skills_dir: "/h/skills",
      members: [{ address: "hermes-agent", name: "", is_agent: true, is_default: true, tool: null }, member("coder"), member("writer", true)] }]);
    const status = (id) => ({ tool_id: `hermes-agent:${id}`, tool_name: `Hermes Agent · ${id}`, status: "installed", path: `/h/${id}/skills/demo-skill`, path_origin: "tool" });
    apiMocks.previewDeleteFromTool.mockResolvedValue({ summary: [], impact: [] });
    render(SkillViewer, { skill: createSkill({ path: "/h/coder/skills/demo-skill", member_statuses: [status("coder"), status("writer")] }), initialTab: "install", onClose: vi.fn(), onChanged: vi.fn() });

    await user.click(await screen.findByRole("button", { name: "管理" }));
    const rows = [...document.querySelectorAll(".tool-status-item")];
    expect(rows.map((row) => row.querySelector(".tool-status-name").textContent)).toEqual(["Hermes Agent · coder", "Hermes Agent · writer", "Hermes Agent · 默认"]);
    expect(rows[1].querySelector(".btn-action-danger")).toBeNull();
    await user.click(rows[0].querySelector(".btn-action-danger"));
    await waitFor(() => expect(apiMocks.previewDeleteFromTool).toHaveBeenCalledWith("demo-skill", "hermes-agent:coder", "/h/coder/skills/demo-skill"));
  });

  it("keeps normal tool-directory entries unlabeled and hides removed source-management actions", async () => {
    const user = userEvent.setup();
    render(SkillViewer, {
      skill: createSkill({
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: "/tmp/codex-skills/demo-skill",
            path_origin: "tool",
          },
        ],
        installed_in: [{ tool_id: "codex", mode: "copy", path: "/tmp/codex-skills/demo-skill" }],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("Demo Skill")).toBeInTheDocument();
    expect(screen.queryByText("本地来源")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "管理" }));

    const localPath = "/tmp/codex-skills/demo-skill";
    expect(screen.getAllByText(localPath)).toHaveLength(2);
    expect(document.querySelector(".tool-status-path")).toHaveTextContent(localPath);
    expect(screen.queryByText("工具目录来源")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "删除" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /切换为|解除/ })).not.toBeInTheDocument();
    expect(screen.queryByText(/统一版本|独立版本/)).not.toBeInTheDocument();
  });

  it("refreshes open detail sources and actions after deleting a tool-directory source", async () => {
    const user = userEvent.setup();
    setModulePerformanceDiagnosticsEnabledState(true);
    const codexPath = "/tmp/codex-skills/github-auth";
    const hermesPath = "/tmp/hermes-skills/github-auth";
    const initialSkill = createSkill({
      name: "github-auth",
      display_name: "github-auth",
      path: codexPath,
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: codexPath,
          path_origin: "tool",
        },
        {
          tool_id: "hermes-agent",
          tool_name: "Hermes Agent",
          status: "installed",
          path: hermesPath,
          path_origin: "tool",
        },
        {
          tool_id: "claude-code",
          tool_name: "Claude Code",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    const refreshedSkill = createSkill({
      name: "github-auth",
      display_name: "github-auth",
      path: hermesPath,
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "notInstalled",
          path: "",
        },
        {
          tool_id: "hermes-agent",
          tool_name: "Hermes Agent",
          status: "installed",
          path: hermesPath,
          path_origin: "tool",
        },
        {
          tool_id: "claude-code",
          tool_name: "Claude Code",
          status: "notInstalled",
          path: "",
        },
      ],
    });

    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "hermes-agent", name: "Hermes Agent", detected: true, skills_dir: "/tmp/hermes-skills" },
      { id: "claude-code", name: "Claude Code", detected: true, skills_dir: "/tmp/claude-skills" },
    ]);
    apiMocks.scanSkillInventory
      .mockResolvedValueOnce({ skills: [initialSkill] });
    apiMocks.scanSkillInventoryEntry.mockResolvedValue(refreshedSkill);
    apiMocks.previewDeleteFromTool.mockResolvedValue({ deletes: [codexPath] });
    apiMocks.executeDeleteFromTool.mockResolvedValue({ deletes: [codexPath] });

    render(SkillViewer, {
      skill: initialSkill,
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    const sourceGroup = await screen.findByRole("group", { name: "来源" });
    expect(within(sourceGroup).getByRole("button", { name: "Codex" })).toBeInTheDocument();
    expect(within(sourceGroup).getByRole("button", { name: "Hermes Agent" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "管理" }));
    const rowsBeforeDelete = Array.from(document.querySelectorAll(".tool-status-item"));
    const codexRowBeforeDelete = rowsBeforeDelete.find((row) => row.textContent?.includes("Codex"));
    expect(codexRowBeforeDelete).toBeTruthy();
    await user.click(within(codexRowBeforeDelete).getByRole("button", { name: "删除" }));
    await waitFor(() => {
      expect(apiMocks.previewDeleteFromTool).toHaveBeenCalledWith("github-auth", "codex", codexPath);
    });
    expect(screen.getByText(/清空废纸篓前，可以在那里恢复/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "移到废纸篓" }));
    await waitFor(() => {
      expect(apiMocks.executeDeleteFromTool).toHaveBeenCalledWith("github-auth", "codex", codexPath);
    });
    expect(apiMocks.scanSkillInventoryEntry).toHaveBeenCalledWith("github-auth");
    expect(apiMocks.scanSkillInventory).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "内容" }));
    await waitFor(() => {
      expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe(`${hermesPath}/SKILL.md`);
    });
    expect(screen.queryByRole("button", { name: "共享目录" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Codex" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "管理" }));
    const rowsAfterDelete = Array.from(document.querySelectorAll(".tool-status-item"));
    const codexRowAfterDelete = rowsAfterDelete.find((row) => row.textContent?.includes("Codex"));
    expect(codexRowAfterDelete).toBeTruthy();
    expect(within(codexRowAfterDelete).queryByRole("button", { name: "链接共享目录" })).not.toBeInTheDocument();
    expect(within(codexRowAfterDelete).getByRole("button", { name: "添加" })).toBeInTheDocument();
    await waitFor(() => {
      expect(loggingApiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "skills",
        view: "detail",
        reason: "delete-from-tool",
        status: "success",
        requestCounts: expect.objectContaining({
          "delete-preview": 1,
          "delete-execute": 1,
          "detail-refresh": 1,
        }),
      }));
    });
  });

  it("keeps previous detail state and records failure when post-delete refresh fails", async () => {
    const user = userEvent.setup();
    setModulePerformanceDiagnosticsEnabledState(true);
    const codexPath = "/tmp/codex-skills/github-auth";
    const hermesPath = "/tmp/hermes-skills/github-auth";
    const initialSkill = createSkill({
      name: "github-auth",
      display_name: "github-auth",
      path: codexPath,
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: codexPath,
          path_origin: "tool",
        },
        {
          tool_id: "hermes-agent",
          tool_name: "Hermes Agent",
          status: "installed",
          path: hermesPath,
          path_origin: "tool",
        },
      ],
    });

    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "hermes-agent", name: "Hermes Agent", detected: true, skills_dir: "/tmp/hermes-skills" },
    ]);
    apiMocks.scanSkillInventory.mockResolvedValueOnce({ skills: [initialSkill] });
    apiMocks.scanSkillInventoryEntry.mockRejectedValue(new Error("scan failed"));
    apiMocks.previewDeleteFromTool.mockResolvedValue({ deletes: [codexPath] });
    apiMocks.executeDeleteFromTool.mockResolvedValue({ deletes: [codexPath] });
    const onChanged = vi.fn();

    render(SkillViewer, {
      skill: initialSkill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged,
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    const rowsBeforeDelete = Array.from(document.querySelectorAll(".tool-status-item"));
    const codexRowBeforeDelete = rowsBeforeDelete.find((row) => row.textContent?.includes("Codex"));
    expect(codexRowBeforeDelete).toBeTruthy();
    await user.click(within(codexRowBeforeDelete).getByRole("button", { name: "删除" }));
    await user.click(screen.getByRole("button", { name: "移到废纸篓" }));

    await waitFor(() => {
      expect(apiMocks.executeDeleteFromTool).toHaveBeenCalledWith("github-auth", "codex", codexPath);
      expect(apiMocks.scanSkillInventoryEntry).toHaveBeenCalledWith("github-auth");
      expect(screen.getByText("删除失败：操作已执行，但刷新最新状态失败。请手动刷新后再继续。")).toBeInTheDocument();
    });
    expect(onChanged).not.toHaveBeenCalled();
    const rowsAfterFailure = Array.from(document.querySelectorAll(".tool-status-item"));
    const codexRowAfterFailure = rowsAfterFailure.find((row) => row.textContent?.includes("Codex"));
    expect(codexRowAfterFailure).toBeTruthy();
    expect(within(codexRowAfterFailure).getByRole("button", { name: "删除" })).toBeInTheDocument();
    await waitFor(() => {
      expect(loggingApiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "skills",
        view: "detail",
        reason: "delete-from-tool",
        status: "failed",
        requestCounts: expect.objectContaining({
          "delete-preview": 1,
          "delete-execute": 1,
          "detail-refresh": 1,
        }),
      }));
    });
  });

  it("deduplicates a tool-opened shared link in content while keeping uninstall available", async () => {
    const user = userEvent.setup();
    setToolsForTest([
      { id: "claude-code", name: "Claude Code", detected: true, skills_dir: "/tmp/claude-skills" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
    ]);
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Shared Docx" });

    render(SkillViewer, {
      skill: createSkill({
        name: "docx",
        display_name: "docx",
        path: "/tmp/claude-skills/docx",
        tool_statuses: [
          {
            tool_id: "claude-code",
            tool_name: "Claude Code",
            status: "variantInstalledSymlink",
            path: "/tmp/claude-skills/docx",
            path_origin: "tool",
            symlink_target: "/shared/docx",
          },
          {
            tool_id: "cursor",
            tool_name: "Cursor",
            status: "variantInstalledCopy",
            path: "/tmp/cursor-skills/docx",
            path_origin: "tool",
          },
        ],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await waitFor(() => {
      expect(apiMocks.listSkillFiles).toHaveBeenCalledWith("/shared/docx");
    });
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("/shared/docx/SKILL.md");
    const sourceGroup = await screen.findByRole("group", { name: "来源" });
    expect(within(sourceGroup).getAllByRole("button", { name: "共享目录" })).toHaveLength(1);
    expect(within(sourceGroup).getByRole("button", { name: "Cursor" })).toBeInTheDocument();
    expect(screen.getByText("当前被 Claude Code 使用")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "管理" }));
    expect(await screen.findByRole("button", { name: "卸载" })).toBeInTheDocument();
  });

  it("filters stale fetched inventory statuses to the current managed tools in content sources", async () => {
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
    ]);
    managedToolIds.set(["cursor"]);
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Cursor" });
    apiMocks.scanSkillInventory.mockResolvedValue({
      skills: [
        createSkill({
          path: "/tmp/codex-skills/demo-skill",
          tool_statuses: [
            {
              tool_id: "codex",
              tool_name: "Codex",
              status: "installed",
              path: "/tmp/codex-skills/demo-skill",
              path_origin: "tool",
            },
            {
              tool_id: "cursor",
              tool_name: "Cursor",
              status: "installed",
              path: "/tmp/cursor-skills/demo-skill",
              path_origin: "tool",
            },
          ],
        }),
      ],
    });

    render(SkillViewer, {
      skill: createSkill({
        path: "/tmp/cursor-skills/demo-skill",
        tool_statuses: [
          {
            tool_id: "cursor",
            tool_name: "Cursor",
            status: "installed",
            path: "/tmp/cursor-skills/demo-skill",
            path_origin: "tool",
          },
        ],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await waitFor(() => {
      expect(apiMocks.scanSkillInventory).toHaveBeenCalled();
    });
    expect(screen.queryByRole("group", { name: "来源" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Codex" })).not.toBeInTheDocument();
    expect(apiMocks.listSkillFiles).toHaveBeenCalledWith("/tmp/cursor-skills/demo-skill");
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("/tmp/cursor-skills/demo-skill/SKILL.md");
  });

  it("labels duplicate tool links separately from their shared target", async () => {
    const user = userEvent.setup();
    setToolsForTest([
      { id: "claude-code", name: "Claude Code", detected: true, skills_dir: "/tmp/claude-skills" },
    ]);
    const toolPath = "/tmp/claude-skills/docx";
    const sharedPath = "/shared/docx";

    render(SkillViewer, {
      skill: createSkill({
        name: "docx",
        display_name: "docx",
        path: sharedPath,
        tool_statuses: [
          {
            tool_id: "claude-code",
            tool_name: "Claude Code",
            status: "variantInstalledSymlink",
            path: toolPath,
            path_origin: "tool",
            symlink_target: sharedPath,
            abnormal_state: "duplicate_sources",
            sources: [
              {
                tool_id: "claude-code",
                tool_name: "Claude Code",
                status: "variantInstalledSymlink",
                path: toolPath,
                path_origin: "tool",
                symlink_target: sharedPath,
              },
              {
                tool_id: "claude-code",
                tool_name: "Claude Code",
                status: "variantInstalledCopy",
                path: sharedPath,
                path_origin: "generic",
              },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    expect(screen.queryByRole("button", { name: "处理异常" })).toBeNull();
    expect(screen.getByRole("button", {name:"卸载"})).toBeEnabled();
    expect(screen.getByText(toolPath)).toBeVisible();
    expect(screen.getAllByText(sharedPath).length).toBeGreaterThan(0);
  });

  it("shows metadata drift as diagnostic-only without delete action", async () => {
    const user = userEvent.setup();
    render(SkillViewer, {
      skill: createSkill({
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "variantDrifted",
            path: "/tmp/codex-skills/demo-skill",
            path_origin: "tool",
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    expect(await screen.findByText("技能内容与智能体元数据不一致，请在智能体内确认后处理。")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "删除" })).not.toBeInTheDocument();
  });

  it("shows duplicate source paths and resolves them through confirmation", async () => {
    const user = userEvent.setup();
    const topPath = "/tmp/codex-skills/executing-plans";
    const nestedPath = "/tmp/codex-skills/superpowers/skills/executing-plans";
    apiMocks.previewCleanupDuplicateSkillSources.mockResolvedValue({ deletes: [nestedPath] });
    apiMocks.executeCleanupDuplicateSkillSources.mockResolvedValue({ deletes: [nestedPath] });

    render(SkillViewer, {
      skill: createSkill({
        name: "executing-plans",
        display_name: "executing-plans",
        path: topPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: topPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              {
                tool_id: "codex",
                tool_name: "Codex",
                status: "installed",
                path: topPath,
                path_origin: "tool",
              },
              {
                tool_id: "codex",
                tool_name: "Codex",
                status: "installed",
                path: nestedPath,
                path_origin: "tool",
              },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    const paths = within(document.querySelector(".tool-status-path-list"));
    expect(paths.getByText(topPath)).toBeInTheDocument();
    expect(paths.getByText(nestedPath)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "删除" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "处理异常" }));

    await screen.findByText("选择一个来源保留，应用会通过确认流程删除其他同名来源；也可以把选中的来源重命名为新技能。");
    expect(screen.queryByText("内容一致")).not.toBeInTheDocument();
    expect(screen.queryByText("内容不同")).not.toBeInTheDocument();
    expect(apiMocks.readSkillFile).not.toHaveBeenCalledWith(topPath, "SKILL.md");
    expect(apiMocks.readSkillFile).not.toHaveBeenCalledWith(nestedPath, "SKILL.md");

    const keepButton = screen.getByRole("button", { name: "保留此来源" });
    expect(keepButton).not.toHaveClass("primary-pill-btn--danger");
    await user.click(keepButton);
    await waitFor(() => {
      expect(apiMocks.previewCleanupDuplicateSkillSources).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        [nestedPath]
      );
    });
    expect(screen.getByText(/清空废纸篓前，可以在那里恢复/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "移到废纸篓" }));
    await waitFor(() => {
      expect(apiMocks.executeCleanupDuplicateSkillSources).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        [nestedPath]
      );
    });
  });

  it("refreshes sources when duplicate cleanup stops partway", async () => {
    const user = userEvent.setup();
    const topPath = "/tmp/codex-skills/executing-plans";
    const nestedPath = "/tmp/codex-skills/superpowers/skills/executing-plans";
    apiMocks.previewCleanupDuplicateSkillSources.mockResolvedValue({ deletes: [nestedPath] });
    apiMocks.executeCleanupDuplicateSkillSources.mockRejectedValue("trash failed");

    render(SkillViewer, {
      skill: createSkill({
        name: "executing-plans",
        display_name: "executing-plans",
        path: topPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: topPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              {
                tool_id: "codex",
                tool_name: "Codex",
                status: "installed",
                path: topPath,
                path_origin: "tool",
              },
              {
                tool_id: "codex",
                tool_name: "Codex",
                status: "installed",
                path: nestedPath,
                path_origin: "tool",
              },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    const paths = within(document.querySelector(".tool-status-path-list"));
    expect(paths.getByText(topPath)).toBeInTheDocument();
    expect(paths.getByText(nestedPath)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "删除" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "处理异常" }));

    await screen.findByText("选择一个来源保留，应用会通过确认流程删除其他同名来源；也可以把选中的来源重命名为新技能。");
    expect(screen.queryByText("内容一致")).not.toBeInTheDocument();
    expect(screen.queryByText("内容不同")).not.toBeInTheDocument();
    expect(apiMocks.readSkillFile).not.toHaveBeenCalledWith(topPath, "SKILL.md");
    expect(apiMocks.readSkillFile).not.toHaveBeenCalledWith(nestedPath, "SKILL.md");

    const keepButton = screen.getByRole("button", { name: "保留此来源" });
    expect(keepButton).not.toHaveClass("primary-pill-btn--danger");
    await user.click(keepButton);
    await waitFor(() => {
      expect(apiMocks.previewCleanupDuplicateSkillSources).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        [nestedPath]
      );
    });
    expect(screen.getByText(/清空废纸篓前，可以在那里恢复/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "移到废纸篓" }));
    await waitFor(() => {
      expect(apiMocks.executeCleanupDuplicateSkillSources).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        [nestedPath]
      );
    });
    expect(await screen.findByText("处理失败：trash failed")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "保留此来源" })).not.toBeInTheDocument();
    expect(apiMocks.scanSkillInventoryEntry).toHaveBeenCalledWith("executing-plans");
  });

  it("keeps distinct client sources selectable and labels the active file", async () => {
    const id = "cursor";
    const name = "Grok Build";
    setToolsForTest([{ id, name, detected: true, capabilities: clientRoots({
      "dedicated-skills": "/test/.cursor/skills", "grok-skills": "/test/.grok/skills",
    }) }]);
    const first = "/test/.cursor/skills/demo";
    const second = "/test/.grok/skills/demo";
    const status = { tool_id: id, tool_name: name, status: "installed", path_origin: "tool", path: first };
    render(SkillViewer, {
      skill: createSkill({ path: first, tool_statuses: [
        { ...status, sources: [status, { ...status, path: second }] },
      ] }),
      initialTab: "content", onClose: vi.fn(), onDelete: vi.fn(), onChanged: vi.fn(),
    });
    const group = await screen.findByRole("group", { name: "来源" });
    expect(within(group).getByRole("button", { name: /Grok Build · APP \/ CLI/ })).toBeVisible();
    await fireEvent.click(within(group).getByRole("button", { name: /Grok Build · CLI/ }));
    expect(await screen.findByText("CLI")).toBeVisible();
  });

  it("does not name clients when an agent has a single copy of the skill", async () => {
    const id = "antigravity-2";
    const name = "Antigravity";
    setToolsForTest([{ id, name, detected: true, capabilities: clientRoots({
      skills: "/test/config/skills", "cli-skills": "/test/cli/skills",
    }) }]);
    const path = "/test/config/skills/demo";
    const status = { tool_id: id, tool_name: name, status: "installed", path_origin: "tool", path };
    const shared = { path: "/test/shared/demo", pathOrigin: "generic", status: "direct_read" };
    render(SkillViewer, {
      skill: createSkill({ path, sharedSources: [shared], tool_statuses: [{ ...status, sources: [
        status,
        { ...status, path: "/test/cli/skills/demo", status: "variant_installed_symlink", symlink_target: shared.path },
      ] }] }),
      initialTab: "content", onClose: vi.fn(),
    });
    const group = await screen.findByRole("group", { name: "来源" });
    expect(within(group).getByRole("button", { name: "Antigravity" })).toBeVisible();
    expect(screen.queryByText(/APP \/ IDE|CLI/)).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "管理" }));
    const limited = await screen.findByText("仅 CLI");
    expect(limited.closest(".tool-status-path-container")).toHaveTextContent("/test/cli/skills/demo");
    expect(screen.queryByText(/APP/)).toBeNull();
  });

  it("distinguishes duplicate content sources with source capsule badges", async () => {
    const topPath = "/tmp/codex-skills/executing-plans";
    const nestedPath = "/tmp/codex-skills/superpowers/skills/executing-plans";

    render(SkillViewer, {
      skill: createSkill({
        name: "executing-plans",
        display_name: "executing-plans",
        path: topPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: topPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: topPath, path_origin: "tool" },
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: nestedPath, path_origin: "tool" },
            ],
          },
        ],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    const sourceGroup = await screen.findByRole("group", { name: "来源" });
    const firstSource = within(sourceGroup).getByRole("button", { name: "Codex 1" });
    const secondSource = within(sourceGroup).getByRole("button", { name: "Codex 2" });

    expect(firstSource).toHaveClass("is-abnormal");
    expect(secondSource).toHaveClass("is-abnormal");
    expect(firstSource).not.toHaveAttribute("title");
    expect(secondSource).not.toHaveAttribute("title");
    expect(within(sourceGroup).getAllByText("1").length).toBeGreaterThan(0);
    expect(within(sourceGroup).getAllByText("2").length).toBeGreaterThan(0);
  });

  it("disables duplicate cleanup for read-only duplicate sources", async () => {
    const user = userEvent.setup();
    const topPath = "/tmp/codex-skills/executing-plans";
    const nestedPath = "/tmp/codex-skills/superpowers/skills/executing-plans";
    setToolsForTest([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        skills_dir: "/tmp/codex-skills",
        capabilities: [
          skillCapability({ id: "codex", name: "Codex", skills_dir: "/tmp/codex-skills" }, "read_only"),
          skillCapability({ id: "codex", name: "Codex", skills_dir: "/tmp/other-writable-root" }),
        ],
      },
    ]);

    render(SkillViewer, {
      skill: createSkill({
        name: "executing-plans",
        display_name: "executing-plans",
        path: topPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: topPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: topPath, path_origin: "tool" },
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: nestedPath, path_origin: "tool" },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    expect(await screen.findByRole("button", { name: "处理异常" })).toBeDisabled();
  });

  it("renames a selected duplicate source through the app-owned confirmation", async () => {
    const user = userEvent.setup();
    const promptSpy = vi.spyOn(window, "prompt");
    const topPath = "/tmp/codex-skills/executing-plans";
    const nestedPath = "/tmp/codex-skills/superpowers/skills/executing-plans";
    apiMocks.previewRenameSkillSource.mockResolvedValue({ creates: ["/tmp/codex-skills/executing-plans-local"], deletes: [topPath] });
    apiMocks.executeRenameSkillSource.mockResolvedValue({ creates: ["/tmp/codex-skills/executing-plans-local"], deletes: [topPath] });

    render(SkillViewer, {
      skill: createSkill({
        name: "executing-plans",
        display_name: "executing-plans",
        path: topPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: topPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: topPath, path_origin: "tool" },
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: nestedPath, path_origin: "tool" },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "处理异常" }));
    await user.click(await screen.findByRole("button", { name: "重命名此来源" }));
    expect(await screen.findByLabelText("新名称")).toHaveValue("executing-plans-local");
    expect(promptSpy).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "继续" }));

    await waitFor(() => {
      expect(apiMocks.previewRenameSkillSource).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        "executing-plans-local"
      );
    });
    await user.click(screen.getByRole("button", { name: "执行" }));
    await waitFor(() => {
      expect(apiMocks.executeRenameSkillSource).toHaveBeenCalledWith(
        "executing-plans",
        topPath,
        "executing-plans-local"
      );
    });

    promptSpy.mockRestore();
  });

  it("keeps direct access out of duplicate cleanup", async () => {
    const user = userEvent.setup();
    const toolPath = "/tmp/codex-skills/demo-skill";
    const sharedPath = "/shared/demo-skill";
    apiMocks.previewCleanupDuplicateSkillSources.mockResolvedValue({
      message: "删除共享目录来源可能影响其他使用共享目录的工具。",
      deletes: [sharedPath],
    });
    apiMocks.executeCleanupDuplicateSkillSources.mockResolvedValue({ deletes: [sharedPath] });

    render(SkillViewer, {
      skill: createSkill({
        path: sharedPath,
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "installed",
            path: toolPath,
            path_origin: "tool",
            abnormal_state: "duplicate_sources",
            sources: [
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: toolPath, path_origin: "tool" },
              { tool_id: "codex", tool_name: "Codex", status: "installed", path: sharedPath, path_origin: "generic" },
            ],
          },
        ],
      }),
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    expect(screen.queryByText("删除共享目录来源可能影响其他使用共享目录的工具。")).not.toBeInTheDocument();

    expect(screen.queryByRole("button", { name: "处理异常" })).toBeNull();
    expect(apiMocks.previewCleanupDuplicateSkillSources).not.toHaveBeenCalled();
    const copy = screen.getByRole("img", {name:/^独立安装/});
    expect(within(copy.closest(".tool-status-item")).getByRole("img", {name:/^读取共享目录/})).toBeVisible();
  });

  it("installs shared-directory sources by symlink", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledSymlink",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "generic",
          symlink_target: "/shared/demo-skill",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewInstall.mockResolvedValue({ creates: ["/tmp/cursor-skills/demo-skill"], changes: [{ changeKind: "create", path: "/tmp/cursor-skills/demo-skill" }] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    await user.click(await screen.findByRole("button", { name: "添加" }));
    await waitFor(() => {
      expect(apiMocks.previewInstall).toHaveBeenCalledWith("demo-skill", "cursor", "symlink", "/shared/demo-skill");
    });
    const dialog = (await screen.findByText("添加到 Cursor")).closest(".confirm-dialog");
    expect(screen.queryByRole("button", { name: "从其他智能体复制" })).not.toBeInTheDocument();
    expect(within(dialog).getByText("链接到：共享目录 · /shared/demo-skill")).toBeInTheDocument();
    expect(within(dialog).queryByText("变更概览")).not.toBeInTheDocument();
    expect(document.querySelectorAll(".tool-status-item")).toHaveLength(2);
    await user.click(within(dialog).getByRole("button", { name: "添加" }));
    await waitFor(() => {
      expect(apiMocks.executeInstall).toHaveBeenCalledWith("demo-skill", "cursor", "symlink", "/shared/demo-skill", "/tmp/cursor-skills/demo-skill");
    });
    expect(await screen.findByRole("status")).toHaveTextContent("已添加到 Cursor");
    expect(apiMocks.previewCopySkillToTool).not.toHaveBeenCalled();
  });

  it("keeps file tree viewing and edit affordances available", async () => {
    const user = userEvent.setup();
    apiMocks.listSkillFiles.mockResolvedValue([
      { relative_path: "SKILL.md", is_dir: false },
      { relative_path: "docs", is_dir: true },
      { relative_path: "docs/guide.md", is_dir: false },
    ]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.readSkillFile.mockResolvedValue("# Guide");

    const { container } = render(SkillViewer, {
      skill: createSkill({
        path: "/shared/demo-skill",
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "variantInstalledSymlink",
            path: "/shared/demo-skill",
            path_origin: "generic",
          },
        ],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("文件")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "docs" }));
    await user.click(screen.getByRole("button", { name: "guide.md" }));

    await waitFor(() => {
      expect(apiMocks.readSkillFile).toHaveBeenCalledWith("/shared/demo-skill", "docs/guide.md");
    });
    expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("/shared/demo-skill/docs/guide.md");
    expect(await screen.findByText("Guide")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "编辑" }));
    expect(screen.getByRole("button", { name: "保存" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "取消" })).toBeInTheDocument();
  });

  it("searches the current Skill file tree and opens a matching file", async () => {
    const user = userEvent.setup();
    apiMocks.listSkillFiles.mockResolvedValue([
      { relative_path: "SKILL.md", is_dir: false },
      { relative_path: "docs", is_dir: true },
      { relative_path: "docs/guide.md", is_dir: false },
    ]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Demo" });
    apiMocks.readSkillFile.mockImplementation((_skillPath, relativePath) => {
      if (relativePath === "docs/guide.md") return Promise.resolve("# Guide\n\nneedle");
      return Promise.resolve("# Demo");
    });

    const { container } = render(SkillViewer, {
      skill: createSkill({
        path: "/shared/demo-skill",
        tool_statuses: [
          {
            tool_id: "codex",
            tool_name: "Codex",
            status: "variantInstalledSymlink",
            path: "/shared/demo-skill",
            path_origin: "generic",
          },
        ],
      }),
      initialTab: "content",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    expect(await screen.findByText("文件")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "搜索" }));
    await user.type(screen.getByPlaceholderText("搜索当前文件树"), "needle");
    expect(container.querySelector(".skill-viewer-management-header")).toHaveClass("skill-viewer-management-header--search-popover");

    await screen.findByRole("region", { name: "当前文件树搜索结果" });
    await user.click(screen.getByText("Demo Skill"));
    expect(screen.queryByRole("region", { name: "当前文件树搜索结果" })).not.toBeInTheDocument();
    await user.click(screen.getByPlaceholderText("搜索当前文件树"));
    const reopenedRegion = await screen.findByRole("region", { name: "当前文件树搜索结果" });
    const guideResult = await within(reopenedRegion).findByRole("button", { name: /guide\.md/ });
    expect(guideResult).toHaveTextContent("needle");
    await user.click(guideResult);
    expect(screen.queryByRole("region", { name: "当前文件树搜索结果" })).not.toBeInTheDocument();

    await waitFor(() => {
      expect(apiMocks.readSkillFile).toHaveBeenCalledWith("/shared/demo-skill", "docs/guide.md");
      expect(document.querySelector(".file-viewer-subtitle")?.textContent).toBe("/shared/demo-skill/docs/guide.md");
    });
    expect(document.querySelector(".md-rendered")?.textContent).toContain("needle");
    expect(document.querySelector(".workspace-search-highlight--active")?.textContent).toBe("needle");
  });

  it("uses real tool-directory copy even when a tool supports external symlinks", async () => {
    const user = userEvent.setup();
    setModulePerformanceDiagnosticsEnabledState(true);
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        skills_dir: "/tmp/cursor-skills",
        allow_external_generic_symlink: true,
      },
    ]);
    const skill = createSkill({
      path: "/tmp/codex-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    const copiedSkill = createSkill({
      path: "/tmp/cursor-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "installed",
          path: "/tmp/cursor-skills/demo-skill",
          path_origin: "tool",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.scanSkillInventoryEntry.mockResolvedValue(copiedSkill);
    apiMocks.previewCopySkillToTool.mockResolvedValue({ creates: ["/tmp/cursor-skills/demo-skill"], changes: [{ changeKind: "create", path: "/tmp/cursor-skills/demo-skill" }] });

    let currentSkill = skill;
    /** @type {(props: any) => Promise<void>} */
    let rerenderViewer = async () => {};
    const onChanged = vi.fn((changedSkill) => {
      currentSkill = createSkill({
        ...currentSkill,
        path: changedSkill?.path || currentSkill.path,
        tool_statuses: changedSkill?.tool_statuses || changedSkill?.toolStatuses || currentSkill.tool_statuses,
      });
      return rerenderViewer({
        skill: currentSkill,
        initialTab: "install",
        onClose: vi.fn(),
          onChanged,
      });
    });
    const rendered = render(SkillViewer, {
      skill: currentSkill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged,
    });
    rerenderViewer = rendered.rerender;

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    expect(screen.queryByLabelText(noSharedInstallWarning)).not.toBeInTheDocument();

    await waitFor(() => {
      expect(apiMocks.previewCopySkillToTool).toHaveBeenCalledWith("demo-skill", "cursor", "/tmp/codex-skills/demo-skill");
    });
    const dialog = (await screen.findByText("添加到 Cursor")).closest(".confirm-dialog");
    expect(within(dialog).getByText("复制自：Codex · /tmp/codex-skills/demo-skill")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "添加" }));
    await waitFor(() => {
      expect(apiMocks.executeCopySkillToTool).toHaveBeenCalledWith("demo-skill", "cursor", "/tmp/codex-skills/demo-skill", "/tmp/cursor-skills/demo-skill");
    });
    expect(apiMocks.scanSkillInventoryEntry).toHaveBeenCalledWith("demo-skill");
    expect(apiMocks.scanSkillInventory).toHaveBeenCalledTimes(1);
    expect(onChanged).toHaveBeenCalledWith(expect.objectContaining({ path: "/tmp/cursor-skills/demo-skill" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "管理" })).toHaveClass("active");
      expect(screen.getByRole("button", { name: "内容" })).not.toHaveClass("active");
    });
    await waitFor(() => {
      expect(loggingApiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "skills",
        view: "detail",
        reason: "copy-from-tool",
        status: "success",
        requestCounts: expect.objectContaining({
          "source-refresh": 1,
          "copy-preview": 1,
          "copy-execute": 1,
          "detail-refresh": 1,
        }),
      }));
    });
  });

  it("does not offer copy from another tool when the only tool source is a shared-backed link", async () => {
    const user = userEvent.setup();
    setToolsForTest([
      { id: "claude-code", name: "Claude Code", detected: true, skills_dir: "/tmp/claude-skills" },
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "workbuddy", name: "WorkBuddy", detected: true, skills_dir: "/tmp/workbuddy-skills" },
    ]);
    const sharedPath = "/shared/docx";
    const skill = createSkill({
      name: "docx",
      display_name: "docx",
      path: sharedPath,
      tool_statuses: [
        {
          tool_id: "claude-code",
          tool_name: "Claude Code",
          status: "variantInstalledSymlink",
          path: "/tmp/claude-skills/docx",
          path_origin: "tool",
          symlink_target: sharedPath,
        },
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: sharedPath,
          path_origin: "generic",
        },
        {
          tool_id: "workbuddy",
          tool_name: "WorkBuddy",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    const rows = Array.from(document.querySelectorAll(".tool-status-item"));
    const workbuddyRow = rows.find((row) => row.textContent?.includes("WorkBuddy"));
    expect(workbuddyRow).toBeTruthy();
    await user.click(await within(workbuddyRow).findByRole("button", { name: "添加" }));
    await waitFor(() => expect(apiMocks.previewInstall).toHaveBeenCalledWith("docx", "workbuddy", "symlink", sharedPath));
    expect(screen.queryByRole("button", { name: "从其他智能体复制" })).not.toBeInTheDocument();
  });

  it("formats copy source timestamps as local date time", async () => {
    const user = userEvent.setup();
    const rawTimestamp = "2026-05-31T18:37:47.719910510+00:00";
    const expectedTimestamp = expectedLocalDateTime(rawTimestamp);
    setToolsForTest([
      { id: "claude-code", name: "Claude Code", detected: true, skills_dir: "/tmp/claude-skills" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
    ]);
    const skill = createSkill({
      name: "audiocraft",
      display_name: "audiocraft-audio-generation",
      path: "/tmp/claude-skills/audiocraft",
      tool_statuses: [
        {
          tool_id: "claude-code",
          tool_name: "Claude Code",
          status: "installed",
          path: "/tmp/claude-skills/audiocraft",
          path_origin: "tool",
          updated_at: rawTimestamp,
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "installed",
          path: "/tmp/cursor-skills/audiocraft",
          path_origin: "tool",
        },
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));

    await screen.findByText("选择来源");
    const picker = document.querySelector(".source-picker-modal");
    expect(picker).toBeTruthy();
    expect(within(picker).getByText(expectedTimestamp)).toBeInTheDocument();
    expect(within(picker).getByText("当前来源")).toBeInTheDocument();
    expect(within(picker).queryByText(rawTimestamp)).not.toBeInTheDocument();
    expect(within(picker).queryByText(/T18:37:47/)).not.toBeInTheDocument();
    expect(within(picker).queryByText(/\+00:00/)).not.toBeInTheDocument();
  });

  it("offers OpenClaw as a writable Skill copy target when capability metadata allows it", async () => {
    const user = userEvent.setup();
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "openclaw", name: "OpenClaw", detected: true, skills_dir: "/tmp/openclaw-skills" },
    ]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "openclaw",
          tool_name: "OpenClaw",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewCopySkillToTool.mockResolvedValue({ creates: ["/tmp/openclaw-skills/demo-skill"] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    await user.click(await screen.findByRole("button", { name: "从其他智能体复制" }));

    await waitFor(() => {
      expect(apiMocks.previewCopySkillToTool).toHaveBeenCalledWith("demo-skill", "openclaw", "/tmp/codex-skills/demo-skill");
    });
  });

  it("starts adding right away when opened from the add-existing list", async () => {
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [{ tool_id: "cursor", tool_name: "Cursor", status: "notInstalled", path: "" }],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewInstall.mockResolvedValue({ creates: ["/tmp/cursor-skills/demo-skill"] });
    render(SkillViewer, { skill, initialTab: "install", initialAction: "add:cursor" });

    const dialog = (await screen.findByText("添加到 Cursor")).closest(".confirm-dialog");
    await userEvent.click(within(dialog).getByText("取消"));
    expect(apiMocks.previewInstall).toHaveBeenCalledTimes(1);
    expect(apiMocks.executeInstall).not.toHaveBeenCalled();
    expect(screen.queryByText("添加到 Cursor")).not.toBeInTheDocument();
  });

  it("offers shared install from a deployable tool directory without install evidence", async () => {
    const user = userEvent.setup();
    const traeCn = {
      id: "trae-cn",
      name: "Trae CN",
      detected: true,
      skills_dir: "/tmp/trae-cn-skills",
    };
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      {
        ...traeCn,
        capabilities: [skillCapabilityWithActions(traeCn, ["view", "read", "copy", "delete", "save"])],
      },
    ]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "trae-cn",
          tool_name: "Trae CN",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewCopySkillToTool.mockResolvedValue({ creates: ["/tmp/trae-cn-skills/demo-skill"] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    expect(await screen.findByRole("button", { name: "从其他智能体复制" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "链接共享目录" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "链接共享目录" }));
    await waitFor(() => {
      expect(apiMocks.previewInstall).toHaveBeenCalledWith("demo-skill", "trae-cn", "symlink", "/shared/demo-skill");
    });
    expect(apiMocks.previewCopySkillToTool).not.toHaveBeenCalled();
  });

  it("does not offer shared install when the tool has no deployable Skill directory", async () => {
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "unknown-tool", name: "Unknown Tool", detected: true, skills_dir: "" },
    ]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/shared/demo-skill",
          path_origin: "generic",
        },
        {
          tool_id: "unknown-tool",
          tool_name: "Unknown Tool",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await screen.findByText("Unknown Tool");
    expect(screen.queryByRole("button", { name: "链接共享目录" })).not.toBeInTheDocument();
  });

  it("keeps the unavailable warning when a local-only Skill has no valid target action", async () => {
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      {
        id: "read-only-tool",
        name: "Read Only Tool",
        detected: true,
        skills_dir: "/tmp/read-only-skills",
        capabilities: [skillCapabilityWithActions(
          { id: "read-only-tool", name: "Read Only Tool", skills_dir: "/tmp/read-only-skills" },
          ["view", "read"]
        )],
      },
    ]);
    const skill = createSkill({
      path: "/tmp/codex-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "read-only-tool",
          tool_name: "Read Only Tool",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await screen.findByText("Read Only Tool");
    expect(screen.getByLabelText(noSharedInstallWarning)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "从其他智能体复制" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "链接共享目录" })).not.toBeInTheDocument();
  });

  it("keeps managed tools visible when inventory omits non-deployable Skill targets", async () => {
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      {
        id: "trae",
        name: "Trae",
        detected: true,
        skills_dir: "",
        capabilities: [{
          id: "skills",
          kind: "skill",
          scope: "tool",
          access: "unknown",
          format: "unknown",
          source_path: "",
          label: "Skills",
        }],
      },
    ]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/shared/demo-skill",
          path_origin: "generic",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await screen.findByText("Trae");
    expect(screen.getByLabelText(noDeployTargetWarning)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "链接共享目录" })).not.toBeInTheDocument();
  });

  it("shows install and copy actions together when shared and tool sources both exist", async () => {
    const user = userEvent.setup();
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" },
      { id: "openclaw", name: "OpenClaw", detected: true, skills_dir: "/tmp/openclaw-skills" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
    ]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "openclaw",
          tool_name: "OpenClaw",
          status: "installed",
          path: "/shared/demo-skill",
          path_origin: "generic",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "链接共享目录" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "从其他智能体复制" })).toBeInTheDocument();
    });
    expect(screen.queryByLabelText(noSharedInstallWarning)).not.toBeInTheDocument();
  });

  it("uninstalls an existing shared-directory symlink without offering materialization", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledSymlink",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
          target_path: "/shared/demo-skill",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewUninstall.mockResolvedValue({ deletes: ["/tmp/codex-skills/demo-skill"] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));
    await waitFor(() => {
      expect(screen.getAllByText("共享目录").length).toBeGreaterThan(0);
    });
    expect(screen.getByRole("button", { name: "卸载" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "转为文件" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "更多操作" })).toHaveAttribute("aria-expanded", "false");

    await user.click(screen.getByRole("button", { name: "卸载" }));
    await waitFor(() => {
      expect(apiMocks.previewUninstall).toHaveBeenCalledWith("demo-skill", "codex", "/tmp/codex-skills/demo-skill");
    });
    await user.click(screen.getByRole("button", { name: "确认执行" }));
    await waitFor(() => {
      expect(apiMocks.executeUninstall).toHaveBeenCalledWith("demo-skill", "codex", "/tmp/codex-skills/demo-skill");
    });
    expect(apiMocks.previewCopySkillToTool).not.toHaveBeenCalled();
  });

  it("shows the full target of a relative link and shortens the home folder", async () => {
    setToolsForTest([{ id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" }]);
    const direct = {path:"/Users/me/.agents/skills/old-name",pathOrigin:"generic",status:"direct_read",symlinkTarget:"../skills/new-name"};
    const skill = createSkill({path:direct.path,sharedSources:[direct],tool_statuses:[{...direct,toolId:"cursor",sources:[direct]}]});
    render(SkillViewer,{skill,initialTab:"install",onClose:vi.fn()});
    await screen.findByText("~/.agents/skills/old-name → ~/.agents/skills/new-name");
  });

  it("keeps multiple client links and direct readers distinct from local copies", async () => {
    setToolsForTest([
      { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills/" },
      { id: "cursor", name: "Cursor", detected: true, skills_dir: "/tmp/cursor-skills" },
    ]);
    const direct = {path:"/shared/demo-skill",pathOrigin:"generic",status:"direct_read",symlinkTarget:"/external/demo"};
    const link = {pathOrigin:"tool",status:"variant_installed_symlink",symlinkTarget:direct.path};
    const sources = [{...link,path:"/tmp/codex-skills/demo-skill",rawLinkTarget:"/external/demo"},{...link,path:"/tmp/codex-skills/cli/demo-skill"},direct];
    const skill = createSkill({path:direct.path,sharedSources:[direct],tool_statuses:[
      {...sources[0],toolId:"codex",sources,abnormalState:"duplicate_sources"},
      {...direct,toolId:"cursor",sources:[direct]},
    ]});
    render(SkillViewer,{skill,initialTab:"install",onClose:vi.fn()});
    const linked = await screen.findByRole("img", {name:/^软链接/});
    expect(within(linked.closest(".tool-status-item")).getByRole("img", {name:/^读取共享目录/})).toBeVisible();
    expect(screen.getByRole("button", { name: "查看" })).toBeVisible();
    expect(screen.getByRole("button", { name: "在 Finder 中显示" })).toBeVisible();
    expect(screen.queryByRole("button",{name:"处理异常"})).toBeNull();
    expect(screen.queryByLabelText("存在多个同名来源")).toBeNull();
    expect(screen.getAllByRole("button",{name:"卸载"})).toHaveLength(2);
    const reader = screen.getByText("Cursor").closest(".tool-status-item");
    expect(within(reader).queryByRole("button",{name:"卸载"})).toBeNull();
    expect(reader.querySelector(".tool-status-path-list")).toBeNull();
    const rows = document.querySelectorAll(".source-management");
    expect(rows).toHaveLength(1);
    expect(rows[0]).toHaveTextContent("/shared/demo-skill → /external/demo");
    expect(Array.from(document.querySelectorAll(".symlink-target-path"), node => node.textContent))
      .toEqual(["/external/demo", "/shared/demo-skill"]);
    const uninstall = sources.slice(0, 2).map(({ path }) =>
      within(screen.getByTitle(path).closest(".tool-status-path-container")).getByRole("button", {name:"卸载"}));
    await userEvent.click(uninstall[1]);
    expect(apiMocks.previewUninstall).toHaveBeenCalledWith("demo-skill", "codex", sources[1].path);
  });

  it("targets only the broken entry even if the primary client link is healthy", async () => {
    const user = userEvent.setup();
    const first = {path:"/tmp/codex-skills/demo-skill",pathOrigin:"tool",status:"variant_installed_symlink",symlinkTarget:"/shared/demo-skill"};
    const broken = {...first,path:"/tmp/codex-skills/cli/demo-skill",status:"broken_symlink",symlinkTarget:"/missing"};
    const skill = createSkill({tool_statuses:[{...first,toolId:"codex",sources:[first,broken]}]});
    render(SkillViewer,{skill,initialTab:"install",onClose:vi.fn()});
    await user.click(await screen.findByRole("button",{name:"清理失效链接"}));
    expect(apiMocks.previewUninstall).toHaveBeenCalledWith("demo-skill","codex",broken.path);
    expect(apiMocks.executeUninstall).not.toHaveBeenCalled();
  });

  it("presents a broken tool link as unavailable cleanup state", async () => {
    const user = userEvent.setup();
    const codebuddy = {
      id: "codebuddy",
      name: "CodeBuddy",
      detected: true,
      skills_dir: "/tmp/codebuddy-skills",
    };
    setToolsForTest([{
      ...codebuddy,
      capabilities: [skillCapabilityWithActions(codebuddy, ["view", "uninstall"])],
    }]);
    const skill = createSkill({
      path: "/tmp/codebuddy-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codebuddy",
          tool_name: "CodeBuddy",
          status: "brokenSymlink",
          path: "/tmp/codebuddy-skills/demo-skill",
          path_origin: "tool",
          symlink_target: "/shared/missing-demo-skill",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, {
      skill,
      initialTab: "install",
      onClose: vi.fn(),
      onChanged: vi.fn(),
    });

    await user.click(screen.getByRole("button", { name: "管理" }));

    expect(await screen.findByText("可用 0/1")).toBeInTheDocument();
    expect(screen.getAllByText("存在失效链接，其他有效入口仍可使用。").length).toBeGreaterThan(0);
    // Home points to this row.
    expect(screen.getByRole("button", { name: "清理失效链接" }).closest("[data-locate='broken-link']")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "链接共享目录" })).not.toBeInTheDocument();
    expect(apiMocks.listSkillFiles).not.toHaveBeenCalledWith("/tmp/codebuddy-skills/demo-skill");
    expect(apiMocks.readSkillContent).not.toHaveBeenCalledWith("/tmp/codebuddy-skills/demo-skill");
  });

  it("keeps direct shared availability distinct from a broken tool link", async () => {
    const user = userEvent.setup();
    const codebuddy = {
      id: "codebuddy",
      name: "CodeBuddy",
      detected: true,
      skills_dir: "/tmp/codebuddy-skills",
    };
    setToolsForTest([{
      ...codebuddy,
      capabilities: [skillCapabilityWithActions(codebuddy, ["view", "uninstall"])],
    }]);
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codebuddy",
          tool_name: "CodeBuddy",
          status: "brokenSymlink",
          path: "/tmp/codebuddy-skills/demo-skill",
          path_origin: "tool",
          symlink_target: "/shared/missing-demo-skill",
          sources: [
            {
              tool_id: "codebuddy",
              tool_name: "CodeBuddy",
              status: "brokenSymlink",
              path: "/tmp/codebuddy-skills/demo-skill",
              path_origin: "tool",
              symlink_target: "/shared/missing-demo-skill",
            },
            {
              tool_id: "codebuddy",
              tool_name: "CodeBuddy",
              status: "variantInstalledCopy",
              path: "/shared/demo-skill",
              path_origin: "generic",
            },
          ],
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });

    render(SkillViewer, { skill, initialTab: "content", onChanged: vi.fn() });

    await waitFor(() => {
      expect(apiMocks.listSkillFiles).toHaveBeenCalledWith("/shared/demo-skill");
    });
    expect(screen.getByText("可用 1/1")).toBeInTheDocument();
    expect(apiMocks.listSkillFiles).not.toHaveBeenCalledWith("/tmp/codebuddy-skills/demo-skill");

    await user.click(screen.getByRole("button", { name: "管理" }));
    expect(await screen.findByRole("button", { name: "清理失效链接" })).toBeInTheDocument();
  });

  it("stops install execution when preview fails", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledCopy",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewInstall.mockRejectedValue(new Error("internal preview policy"));

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    await user.click(await screen.findByRole("button", { name: "链接共享目录" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(apiMocks.executeInstall).not.toHaveBeenCalled();
    expect(screen.queryByText("internal preview policy")).not.toBeInTheDocument();
  });

  it("stops install before confirmation when preview has no path changes", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledCopy",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
        {
          tool_id: "cursor",
          tool_name: "Cursor",
          status: "notInstalled",
          path: "",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewInstall.mockResolvedValue({});

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "添加" }));
    await user.click(await screen.findByRole("button", { name: "链接共享目录" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "确认执行" })).not.toBeInTheDocument();
    expect(apiMocks.executeInstall).not.toHaveBeenCalled();
  });

  it("stops uninstall execution when preview fails", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledSymlink",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
          symlink_target: "/shared/demo-skill",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewUninstall.mockRejectedValue(new Error("internal uninstall policy"));

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "卸载" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(apiMocks.executeUninstall).not.toHaveBeenCalled();
    expect(screen.queryByText("internal uninstall policy")).not.toBeInTheDocument();
  });

  it("stops uninstall before confirmation when preview change has no path", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/shared/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledSymlink",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
          symlink_target: "/shared/demo-skill",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewUninstall.mockResolvedValue({
      changes: [{ changeKind: "delete", path: "" }],
    });

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "卸载" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "确认执行" })).not.toBeInTheDocument();
    expect(apiMocks.executeUninstall).not.toHaveBeenCalled();
  });

  it("stops tool-source delete execution when preview fails", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/tmp/codex-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledCopy",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewDeleteFromTool.mockRejectedValue(new Error("internal delete policy"));

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "删除" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(apiMocks.executeDeleteFromTool).not.toHaveBeenCalled();
    expect(screen.queryByText("internal delete policy")).not.toBeInTheDocument();
  });

  it("stops tool-source delete before confirmation for an unknown preview shape", async () => {
    const user = userEvent.setup();
    const skill = createSkill({
      path: "/tmp/codex-skills/demo-skill",
      tool_statuses: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "variantInstalledCopy",
          path: "/tmp/codex-skills/demo-skill",
          path_origin: "tool",
        },
      ],
    });
    apiMocks.scanSkillInventory.mockResolvedValue({ skills: [skill] });
    apiMocks.previewDeleteFromTool.mockResolvedValue({ outcome: "ok" });

    render(SkillViewer, { skill, initialTab: "install", onChanged: vi.fn() });
    await user.click(screen.getByRole("button", { name: "管理" }));
    await user.click(await screen.findByRole("button", { name: "删除" }));

    expect(await screen.findByText("无法生成操作预览，已停止执行且未修改文件。请刷新后重试。")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "移到废纸篓" })).not.toBeInTheDocument();
    expect(apiMocks.executeDeleteFromTool).not.toHaveBeenCalled();
  });

  it.each([{deletes:[""]}, {deletes:["/shared/demo-skill"], blockers:["policy"]}, null])("does not execute an invalid shared deletion preview %j", async preview => {
    const user = userEvent.setup();
    apiMocks.changeSharedSource.mockResolvedValue([preview,"rev"]);
    render(SkillViewer, {skill:createSkill({path:"/shared/demo-skill"}), initialTab:"install", onClose:vi.fn()});
    await user.click(await screen.findByLabelText("更多操作"));
    await user.click(screen.getByRole("button", { name:"删除此来源" }));
    expect(apiMocks.changeSharedSource).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("button",{name:"移到废纸篓"})).toBeNull();
  });

  it("deletes only the selected shared source after preview and confirmation", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    const path = "/shared/demo-skill";
    apiMocks.changeSharedSource.mockResolvedValue([{ deletes:[path] },"rev"]);
    render(SkillViewer, {skill:createSkill({path,sharedSources:[{path,pathOrigin:"generic",status:"direct_read"}]}), initialTab:"install", onClose});
    expect(screen.queryByRole("button",{name:"删除技能"})).toBeNull();
    await user.click(await screen.findByLabelText("更多操作"));
    await user.click(screen.getByRole("button", { name:"删除此来源" }));
    expect(document.querySelector(".source-menu")).toBeNull();
    expect(apiMocks.changeSharedSource).toHaveBeenCalledWith("demo-skill", path, true);
    await user.click(await screen.findByRole("button", { name:"移到废纸篓" }));
    expect(apiMocks.changeSharedSource).toHaveBeenLastCalledWith("demo-skill", path, true, "rev");
    expect(onClose).toHaveBeenCalled();
  });

  it("keeps a new error for its full time after an earlier operation", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
      const path = "/shared/demo-skill";
      const execute = (reason) => apiMocks.changeSharedSource
        .mockResolvedValueOnce([{ deletes:[path] },"rev"])
        .mockRejectedValueOnce("trash_failed: " + reason);
      const remove = async () => {
        await user.click(await screen.findByLabelText("更多操作"));
        await user.click(screen.getByRole("button", { name:"删除此来源" }));
        await user.click(await screen.findByRole("button", { name:"移到废纸篓" }));
      };
      render(SkillViewer, {skill:createSkill({path,sharedSources:[{path,pathOrigin:"generic",status:"direct_read"}]}), initialTab:"install", onClose:vi.fn()});
      execute("first");
      await remove();
      expect(await screen.findByText("无法移到废纸篓，文件仍在原处。请检查文件夹权限后重试。系统提示：first")).toBeInTheDocument();
      await vi.advanceTimersByTimeAsync(6000);
      execute("second");
      await remove();
      await screen.findByText(/系统提示：second/);
      await vi.advanceTimersByTimeAsync(5000);
      expect(screen.getByText(/系统提示：second/)).toBeInTheDocument();
      await vi.advanceTimersByTimeAsync(4000);
      expect(screen.queryByText(/系统提示：second/)).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([["symlink", undefined, false], ["file", "/elsewhere/demo-skill", true]])("describes shared removal from the fresh %s preview", async (entryKind, targetPath, trash) => {
    const user = userEvent.setup();
    const path = "/shared/demo-skill";
    const change = { changeKind:"delete", action:"delete_skill", skillName:"demo-skill", subject:"shared", path, entryKind };
    apiMocks.changeSharedSource.mockResolvedValue([{ deletes:[path], changes:[change] },"rev"]);
    render(SkillViewer, {skill:createSkill({path,sharedSources:[{path,targetPath,pathOrigin:"generic",status:"direct_read"}]}), initialTab:"install", onClose:vi.fn()});
    await user.click(await screen.findByLabelText("更多操作"));
    await user.click(screen.getByRole("button", { name:targetPath ? "仅移除共享链接" : "删除此来源" }));
    expect(await screen.findByRole("button", { name:trash ? "移到废纸篓" : "确认执行" })).toBeInTheDocument();
    expect(Boolean(screen.queryByText(/清空废纸篓前，可以在那里恢复/))).toBe(trash);
  });

  it("keeps only one source menu open and dismisses it before the viewer", async () => {
    const codex = { id: "codex", name: "Codex", detected: true, skills_dir: "/tmp/codex-skills" };
    setToolsForTest([{ ...codex, capabilities: [skillCapabilityWithActions(codex, ["view", "read", "save", "delete"])] }]);
    const user = userEvent.setup();
    const onClose = vi.fn();
    const shared = {path:"/shared/demo-skill",pathOrigin:"generic",status:"direct_read"};
    const local = {toolId:"codex",path:"/tmp/codex-skills/demo-skill",pathOrigin:"tool",status:"variant_installed_copy"};
    render(SkillViewer, {skill:createSkill({path:shared.path,sharedSources:[shared],tool_statuses:[local]}),initialTab:"install",onClose});
    const [first, second] = await screen.findAllByRole("button", {name:"更多操作"});
    const tab = first.closest(".install-tab");
    const menu = () => tab.querySelector(".source-menu");
    await user.click(first);
    expect(first).toHaveAttribute("aria-expanded", "true");
    await user.click(second);
    expect(first).toHaveAttribute("aria-expanded", "false");
    expect(second).toHaveAttribute("aria-expanded", "true");
    expect(tab.querySelectorAll(".source-menu")).toHaveLength(1);
    await user.click(second);
    expect(menu()).toBeNull();
    await user.click(first);
    await user.click(tab);
    expect(menu()).toBeNull();
    await user.click(second);
    await fireEvent.scroll(tab);
    expect(menu()).toBeNull();
    tab.getBoundingClientRect = () => ({top: 0, bottom: 400, height: 400});
    first.parentElement.getBoundingClientRect = () => ({top: 360, bottom: 399});
    await user.click(first);
    expect(menu()).toHaveClass("opens-up");
    expect(within(menu()).getByRole("button", {name:"删除此来源"})).toHaveClass("danger");
    await user.keyboard("{Escape}");
    expect(menu()).toBeNull();
    expect(first).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("keeps the draft after a save conflict and reloads the file on cancel", async () => {
    const user = userEvent.setup();
    apiMocks.listSkillFiles.mockResolvedValue([{ relative_path: "SKILL.md", is_dir: false }]);
    apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# Opened" });
    apiMocks.writeSkillFile.mockRejectedValueOnce("configuration_changed").mockRejectedValueOnce("disk full");
    render(SkillViewer, { props: { skill: createSkill(), initialTab: "content" } });

    for (const message of [/文件已被其他程序修改或移除/, /保存失败：disk full/]) {
      await user.click(await screen.findByRole("button", { name: "编辑" }));
      const editor = /** @type {HTMLElement} */ (document.querySelector(".cm-content"));
      await user.click(editor);
      await user.keyboard("draft ");
      await user.click(screen.getByRole("button", { name: "保存" }));
      expect(await screen.findByRole("alert")).toHaveTextContent(message);
      expect(document.querySelector(".cm-content")).toHaveTextContent("draft");
      apiMocks.readSkillContent.mockResolvedValue({ skill_md_content: "# External" });
      await user.click(screen.getByRole("button", { name: "取消" }));
      await user.click(await screen.findByRole("button", { name: "放弃" }));
      expect(await screen.findByRole("heading", { name: "External" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).toBeNull();
    }
    expect(apiMocks.writeSkillFile.mock.calls.map(call => call[3])).toEqual(["# Opened", "# External"]);
  });

  it("compares two independent sources without writing either", async () => {
    const user = userEvent.setup();
    const shared = {path:"/shared/demo-skill",pathOrigin:"generic",status:"direct_read"};
    const local = {toolId:"codex",path:"/tmp/codex-skills/demo-skill",pathOrigin:"tool",status:"variant_installed_copy"};
    apiMocks.listSkillFiles.mockResolvedValue(["SKILL.md", ".DS_Store", "data/.DS_Store", ".rules"]
      .map(relative_path => ({relative_path, is_dir:false})));
    apiMocks.readSkillFile.mockImplementation(async path => path === shared.path ? "first" : "second");
    apiMocks.diffSkillText.mockResolvedValue("-first\n+second");
    render(SkillViewer, {skill:createSkill({path:shared.path,sharedSources:[shared],tool_statuses:[local]}),initialTab:"install",onClose:vi.fn()});
    await user.click(await screen.findByRole("button",{name:"对比来源"}));
    expect(await screen.findByText("+second")).toBeVisible();
    const dialog = screen.getByRole("dialog", {name:"对比来源"});
    const compare = within(dialog);
    expect(compare.getByRole("combobox", {name:"左侧来源"})).toHaveAttribute("title", shared.path);
    expect(compare.getByRole("combobox", {name:"右侧来源"})).toHaveAttribute("title", local.path);
    expect(compare.queryByText(/\.DS_Store/)).toBeNull();
    expect(compare.getByText(".rules")).toBeVisible();
    expect(apiMocks.readSkillFile).not.toHaveBeenCalledWith(expect.anything(), expect.stringContaining(".DS_Store"));
    await user.click(compare.getByRole("button", {name:"关闭 (Esc)"}));
    expect(dialog).not.toBeInTheDocument();
    expect(screen.getByRole("button",{name:"对比来源"})).toBeVisible();
    expect(apiMocks.diffSkillText).toHaveBeenCalledWith("first","second");
    expect(apiMocks.writeSkillFile).not.toHaveBeenCalled();
  });
});
