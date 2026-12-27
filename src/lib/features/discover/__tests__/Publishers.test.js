import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  openRepository: vi.fn(), cancelOpening: vi.fn(), refreshRepository: vi.fn(), inspectSkill: vi.fn(), readRemoteFile: vi.fn(), addSkill: vi.fn(),
  listPlugins: vi.fn(), getPluginTargets: vi.fn(), inspectPlugin: vi.fn(), getPluginCommand: vi.fn(), changePlugin: vi.fn(),
}));
const opener = vi.hoisted(() => ({ openUrl: vi.fn() }));
const skillsApi = vi.hoisted(() => ({ scanSkillInventory: vi.fn() }));

vi.mock("$lib/features/discover/api/discover.js", async (original) => ({ ...(await original()), ...api }));
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), ...skillsApi }));
// Finding a button among hundreds of cards takes seconds here. `catalog.test.js` covers the whole list.
vi.mock("$lib/features/discover/domain/catalog.js", async (original) => {
  const all = /** @type {any} */ (await original());
  return { ...all, CATALOG: all.CATALOG.filter((/** @type {any} */ row) => /^(anthropics|mattpocock|cloudflare|cursor)\//.test(row.repo)) };
});
vi.mock("@tauri-apps/plugin-opener", () => opener);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import DiscoverModule from "$lib/features/discover/components/DiscoverModule.svelte";
import { invalidateSkillInventory } from "$lib/features/skills/index.js";
import { activeView, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";

const plugin = (/** @type {string} */ name, /** @type {any} */ more = {}) => ({ id: `${name}@market`, name, title: name, title_zh: "", description_zh: "", description: `About ${name}`, category: "development", author: "", homepage: "", state: "no", ...more });
const skill = { folder: "skills/tdd", name: "tdd", description: "Tests first", copy: "none" };
const listing = { id: 7, repo: "mattpocock/skills", branch: "HEAD", picked: null, cached: false, skills: [skill] };

beforeEach(() => {
  vi.resetAllMocks();
  locale.set("en");
  tools.set([{ id: "claude-code", name: "Claude Code", detected: true }, { id: "codex", name: "Codex", detected: true }]);
  activeView.set("discover");
  invalidateSkillInventory();
  skillsApi.scanSkillInventory.mockResolvedValue({ skills: [] });
  opener.openUrl.mockResolvedValue(null);
  api.cancelOpening.mockResolvedValue(null);
  api.refreshRepository.mockResolvedValue(false);
  api.readRemoteFile.mockResolvedValue("# Hello");
  api.openRepository.mockImplementation(async (/** @type {string} */ address) => (/skills\.sh/.test(address) ? { ...listing, picked: skill.folder } : listing));
  api.inspectSkill.mockResolvedValue({
    files: [{ path: "SKILL.md", script: false }], skipped: [], runs_commands: false, shared_readers: ["codex"],
    places: [{ id: "generic", root: "/home/.agents/skills", existing: [] }],
  });
  api.listPlugins.mockImplementation(async (/** @type {string} */ agent) => ({
    program: agent === "claude-code", plugins: agent === "codex" ? [plugin("cloudflare")] : [plugin("mattpocock-skills"), plugin("cloudflare"), plugin("someone-else")],
  }));
});
afterEach(cleanup);

const click = (/** @type {string | RegExp} */ name) => fireEvent.click(screen.getByRole("button", { name }));
const section = (/** @type {string} */ name) => within(screen.getByRole("region", { name }));

describe("the list of publishers", () => {
  it("comes first, needs no connection and finds people and organizations", async () => {
    render(DiscoverModule);
    expect(screen.getByRole("button", { name: "Matt Pocock" })).toBeInTheDocument();
    await click("Organizations");
    expect(screen.queryByRole("button", { name: "Matt Pocock" })).toBeNull();
    await click("All");
    await fireEvent.input(screen.getByRole("textbox", { name: "Search people and organizations" }), { target: { value: "土豆姐" } });
    expect(screen.getByRole("button", { name: "Lauren Tan" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Matt Pocock" })).toBeNull();
    expect(api.listPlugins).not.toHaveBeenCalled();
    expect(api.openRepository).not.toHaveBeenCalled();
  });
});

describe("the page of a publisher", () => {
  it("shows every kind, and only the plugins that the agents offer", async () => {
    render(DiscoverModule);
    await click("Cloudflare");
    expect(section("Skills").getByRole("button", { name: "web-perf" })).toBeInTheDocument();
    expect(section("MCP").getByRole("button", { name: "Install Cloudflare Docs" })).toBeInTheDocument();
    await waitFor(() => expect(section("Plugins").getAllByRole("button", { name: "cloudflare" })).toHaveLength(2));
    // Without its command line, Codex cannot add anything.
    expect(section("Plugins").getAllByRole("button", { name: "Install cloudflare" })).toHaveLength(1);
    expect(section("Plugins").queryByText("someone-else")).toBeNull();
    expect(section("Plugins").getByText(/you will have them twice/)).toBeInTheDocument();
    await click("Back");
    expect(screen.getByRole("button", { name: "Matt Pocock" })).toBeInTheDocument();
  });

  it("adds a Skill, and the Skills tab knows about it", async () => {
    render(DiscoverModule);
    await click("Matt Pocock");
    api.addSkill.mockResolvedValue([{ id: "generic", path: "/home/.agents/skills/tdd", error: null }]);
    await click("Install tdd");
    await screen.findByRole("radio", { name: /Shared folder/ });
    skillsApi.scanSkillInventory.mockResolvedValue({ skills: [{ name: "tdd" }] });
    invalidateSkillInventory();
    await click("Install");
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/tdd", [{ id: "generic", root: "/home/.agents/skills" }]);
    await fireEvent.click(await screen.findByRole("button", { name: "Done" }));
    expect(await section("Skills").findByText("Installed")).toBeInTheDocument();
    await click("Skills");
    expect(screen.getAllByText("Installed").filter((label) => !label.closest("[hidden]"))).toHaveLength(1);
  });

  it("changes the plugin of the agent it was chosen for", async () => {
    api.listPlugins.mockImplementation(async (/** @type {string} */ agent) => ({ program: true, plugins: [plugin("cloudflare", { state: agent === "codex" ? "yes" : "no" })] }));
    api.inspectPlugin.mockResolvedValue({ skills: [], commands: [], agents: [], mcp: [], lsp: [], hooks: [] });
    api.getPluginCommand.mockResolvedValue("codex plugin remove cloudflare");
    render(DiscoverModule);
    await click("Cloudflare");
    await fireEvent.click(await screen.findByRole("button", { name: "Uninstall cloudflare" }));
    await waitFor(() => expect(api.getPluginCommand).toHaveBeenCalledWith("codex", "cloudflare@market", false));
  });

  it("says why plugins are missing and keeps the rest", async () => {
    api.listPlugins.mockRejectedValue("offline");
    render(DiscoverModule);
    await click("Matt Pocock");
    await waitFor(() => expect(section("Plugins").queryByText(/Loading|Reading/)).toBeNull());
    expect(section("Plugins").queryAllByRole("button")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Install tdd" })).toBeInTheDocument();
  });

  it("opens the whole repository and comes back to the page", async () => {
    render(DiscoverModule);
    await click("Matt Pocock");
    await click("All Skills in the repository");
    expect(await screen.findByRole("heading", { name: "mattpocock/skills" })).toBeVisible();
    const back = screen.getAllByRole("button", { name: "Back" }).find((button) => !button.closest("[hidden]"));
    await fireEvent.click(/** @type {HTMLElement} */ (back));
    expect(screen.getByRole("heading", { name: "Matt Pocock" }).closest("[hidden]")).toBeNull();
  });

  it("returns to the tab it was opened from", async () => {
    render(DiscoverModule);
    await click("Skills");
    const names = screen.getAllByRole("button", { name: "Matt Pocock" }).filter((button) => !button.closest("[hidden]"));
    await fireEvent.click(names[0]);
    expect(screen.getByRole("heading", { name: "Matt Pocock" }).closest("[hidden]")).toBeNull();
    await click("Back");
    expect(screen.getByRole("button", { name: "Skills" })).toHaveAttribute("aria-current", "page");
  });

  it("shows how to install a kit without leaving", async () => {
    const writeText = vi.fn().mockRejectedValueOnce(new Error("no")).mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    render(DiscoverModule);
    await click("Lauren Tan");
    await click("How to install pstack");
    const dialog = within(screen.getByRole("dialog", { name: "pstack" }));
    expect(opener.openUrl).not.toHaveBeenCalled();
    await click("Copy the message for your agent");
    expect(await dialog.findByText(/Could not copy/)).toBeInTheDocument();
    await click("Copy the message for your agent");
    expect(await dialog.findByText("Copied")).toBeInTheDocument();
    expect(writeText.mock.lastCall?.[0]).toMatch(/pstack#install[\s\S]*wait for my OK/);
    await click("Copy the commands for Claude Code");
    expect(writeText).toHaveBeenLastCalledWith("/plugin marketplace add cursor/plugins\n/plugin install pstack@cursor-plugins");
    await click("Author's instructions");
    await waitFor(() => expect(opener.openUrl).toHaveBeenCalledWith("https://github.com/cursor/plugins/tree/main/pstack#install"));
    vi.unstubAllGlobals();
  });
});
