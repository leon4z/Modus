import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  searchSkills: vi.fn(), openRepository: vi.fn(), cancelOpening: vi.fn(), refreshRepository: vi.fn(), inspectSkill: vi.fn(), readRemoteFile: vi.fn(), addSkill: vi.fn(),
}));
const opener = vi.hoisted(() => ({ openUrl: vi.fn() }));

const skillsApi = vi.hoisted(() => ({ scanSkillInventory: vi.fn() }));

vi.mock("$lib/features/discover/api/discover.js", () => api);
// Finding a button among hundreds of cards takes seconds here. `catalog.test.js` covers the whole list.
vi.mock("$lib/features/discover/domain/catalog.js", async (original) => {
  const all = /** @type {any} */ (await original());
  return { ...all, CATALOG: all.CATALOG.filter((/** @type {any} */ row) => /^(anthropics|mattpocock|cloudflare|cursor)\//.test(row.repo)) };
});
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), ...skillsApi }));
vi.mock("@tauri-apps/plugin-opener", () => opener);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import DiscoverModule from "$lib/features/discover/components/DiscoverModule.svelte";
import { existingCopies, githubUrl, isAddress } from "$lib/features/discover/domain/discover.js";
import { fileRows } from "$lib/shared/utils/fileRows.js";
import { invalidateSkillInventory, requestedSkill } from "$lib/features/skills/index.js";
import { activeView, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";
import { renderSafeMarkdown } from "$lib/shared/utils/markdown.js";

const pdf = { folder: "skills/pdf", name: "pdf", description: "Work with PDF files", copy: "none" };
const listing = { id: 7, repo: "a/b", branch: "HEAD", picked: null, cached: false, skills: [pdf, { ...pdf, folder: "old/pdf", copy: "different" }] };
const one = { ...listing, picked: "skills/pdf" };
const shared = { id: "generic", root: "/home/.agents/skills", existing: [] };
const claude = { id: "claude-code", root: "/home/.claude/skills", existing: [] };
const codex = { id: "codex", root: "/home/.codex/skills", existing: [] };

/** @param {any} [more] */
function detail(more = {}) {
  return {
    files: [{ path: "SKILL.md", script: false }, { path: "scripts/run.sh", script: true }],
    skipped: [], runs_commands: false, places: [shared, claude, codex], shared_readers: ["codex"], ...more,
  };
}

describe("Discover", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.useRealTimers();
    locale.set("en");
    tools.set([{ id: "claude-code", name: "Claude Code", detected: true }, { id: "codex", name: "Codex", detected: true }]);
    activeView.set("discover");
    requestedSkill.set(null);
    api.searchSkills.mockResolvedValue([{ repo: "a/b", skill: "pdf", name: "pdf", installs: 1200, taken: false }]);
    invalidateSkillInventory();
    skillsApi.scanSkillInventory.mockResolvedValue({ skills: [] });
    // A skills.sh address and a folder name one skill, everything else a repository.
    api.openRepository.mockImplementation(async (/** @type {string} */ address) => (/skills\.sh|\/tree\//.test(address) ? one : listing));
    api.refreshRepository.mockResolvedValue(false);
    api.cancelOpening.mockResolvedValue(null);
    api.inspectSkill.mockResolvedValue(detail());
    api.readRemoteFile.mockResolvedValue("# Hello");
    api.addSkill.mockImplementation(async (_id, _folder, targets) =>
      targets.map((/** @type {any} */ target) => ({ id: target.id, path: `${target.root}/pdf`, error: null })));
  });
  afterEach(cleanup);

  async function openSkills() {
    render(DiscoverModule);
    await fireEvent.click(screen.getByRole("button", { name: "Skills" }));
  }

  /** @param {string} address */
  async function openAddress(address) {
    await fireEvent.input(field(), { target: { value: address } });
    await fireEvent.click(screen.getByRole("button", { name: "Open" }));
  }

  const field = () => screen.getByRole("textbox", { name: "Search Skills, or paste a GitHub link" });

  /** @param {string} name */
  const catalogButton = (name) => screen.getByRole("button", { name });

  async function openAdd() {
    await openSkills();
    await fireEvent.click(catalogButton("Install pdf"));
    const dialog = await screen.findByRole("dialog", { name: "Install “pdf”" });
    await within(dialog).findByRole("radio", { name: /Shared folder/ });
    return within(dialog).getByRole("button", { name: "Install" });
  }

  it("shows chosen Skills by purpose without connecting to anything", async () => {
    await openSkills();
    expect(catalogButton("pdf")).toBeInTheDocument();
    await fireEvent.click(catalogButton("Design"));
    expect(screen.queryByRole("button", { name: "pdf" })).not.toBeInTheDocument();
    expect(catalogButton("frontend-design")).toBeInTheDocument();
    expect(api.searchSkills).not.toHaveBeenCalled();
    expect(api.openRepository).not.toHaveBeenCalled();
  });

  it("opens a Skill for reading only, over the list", async () => {
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    const dialog = await screen.findByRole("dialog", { name: "pdf" });
    expect(await within(dialog).findByText(/Scripts or programs: 1/)).toBeInTheDocument();
    expect(api.inspectSkill.mock.calls.every(([, , options]) => !options?.places)).toBe(true);
    await fireEvent.click(within(dialog).getByRole("button", { name: "Close (Esc)" }));
    expect(api.addSkill).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(catalogButton("frontend-design")).toBeInTheDocument();
  });

  it("shows the copy on this Mac first, then a newer one", async () => {
    /** @type {(value: any) => void} */
    let finish = () => {};
    api.openRepository.mockResolvedValueOnce({ ...one, cached: true }).mockResolvedValue({ ...one, id: 8, cached: true });
    api.refreshRepository.mockReturnValue(new Promise((resolve) => { finish = resolve; }));
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenCalledWith(7, "skills/pdf", "SKILL.md"));
    finish(true);
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenLastCalledWith(8, "skills/pdf", "SKILL.md"));
  });

  it("adds exactly the files that were read", async () => {
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenCalled());
    await fireEvent.click(screen.getByRole("button", { name: "Close (Esc)" }));
    api.openRepository.mockResolvedValue({ ...one, id: 99 });
    await fireEvent.click(catalogButton("Install pdf"));
    await screen.findByRole("radio", { name: /Shared folder/ });
    await fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "generic", root: shared.root }]);
  });

  it("goes from reading to adding the same files", async () => {
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await within(await screen.findByRole("dialog", { name: "pdf" })).findByText("Hello");
    // Its version counts as current a moment after the text appears.
    await new Promise((resolve) => setTimeout(resolve));
    api.openRepository.mockResolvedValue({ ...one, id: 99 });
    await fireEvent.click(within(screen.getByRole("dialog", { name: "pdf" })).getByRole("button", { name: "Install" }));
    await screen.findByRole("radio", { name: /Shared folder/ });
    expect(screen.queryByRole("dialog", { name: "pdf" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "generic", root: shared.root }]);
  });

  it("checks again and says so when the version that was read is no longer the newest", async () => {
    // The page is closed before GitHub has answered.
    api.openRepository.mockResolvedValue({ ...one, cached: true, version: "a" });
    api.refreshRepository.mockReturnValueOnce(new Promise(() => {}));
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenCalled());
    await fireEvent.click(screen.getByRole("button", { name: "Close (Esc)" }));
    api.openRepository.mockResolvedValueOnce({ ...one, cached: true, version: "a" }).mockResolvedValue({ ...one, id: 8, cached: true, version: "b" });
    api.refreshRepository.mockResolvedValue(true);
    await fireEvent.click(catalogButton("Install pdf"));
    expect(await screen.findByText("Newer than the version you viewed")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(api.addSkill).toHaveBeenCalledWith(8, "skills/pdf", expect.anything());
  });

  it("does not count a newer version whose text never appeared as read", async () => {
    api.openRepository.mockResolvedValueOnce({ ...one, cached: true, version: "a" }).mockResolvedValue({ ...one, id: 8, cached: true, version: "b" });
    api.refreshRepository.mockResolvedValueOnce(true);
    api.readRemoteFile.mockImplementation((/** @type {number} */ id) => id === 8 ? Promise.reject("too_large") : Promise.resolve("# Hello"));
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenCalledWith(8, "skills/pdf", "SKILL.md"));
    await fireEvent.click(screen.getByRole("button", { name: "Close (Esc)" }));
    await fireEvent.click(catalogButton("Install pdf"));
    expect(await screen.findByText("Newer than the version you viewed")).toBeInTheDocument();
  });

  it("does not add a Skill that was read once its repository is gone", async () => {
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    await waitFor(() => expect(api.readRemoteFile).toHaveBeenCalled());
    await fireEvent.click(screen.getByRole("button", { name: "Close (Esc)" }));
    api.openRepository.mockRejectedValue("not_found");
    await fireEvent.click(catalogButton("Install docx"));
    await screen.findByRole("alert");
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await fireEvent.click(catalogButton("Install pdf"));
    await screen.findByRole("alert");
    expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  });

  it("does not fall back to the old copy when the newer one cannot be read", async () => {
    api.openRepository.mockResolvedValue({ ...one, cached: true });
    api.refreshRepository.mockRejectedValue("too_large");
    await openSkills();
    await fireEvent.click(catalogButton("Install pdf"));
    await screen.findByRole("alert");
    expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  });

  it("keeps the add window on its Skill when the list behind it is used", async () => {
    await openAdd();
    await fireEvent.click(catalogButton("Install docx"));
    expect(screen.getByRole("dialog", { name: "Install “pdf”" })).toBeInTheDocument();
  });

  it("checks for a newer version before adding from the copy on this Mac", async () => {
    api.openRepository.mockResolvedValueOnce({ ...one, cached: true }).mockResolvedValue({ ...one, id: 8, cached: true });
    api.refreshRepository.mockResolvedValue(true);
    await fireEvent.click(await openAdd());
    expect(api.addSkill).toHaveBeenCalledWith(8, "skills/pdf", expect.anything());
  });

  it("adds from the copy without a network, but not when the repository is gone", async () => {
    api.openRepository.mockResolvedValue({ ...one, cached: true });
    api.refreshRepository.mockRejectedValue("offline");
    expect(await openAdd()).toBeEnabled();
    cleanup();
    api.refreshRepository.mockRejectedValue("not_found");
    await openSkills();
    await fireEvent.click(catalogButton("Install pdf"));
    expect(await screen.findByRole("alert")).toHaveTextContent(/cannot be found|not found/i);
    expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  });

  it("keeps the search of each tab in the toolbar, with what was typed", async () => {
    await openSkills();
    const toolbar = /** @type {HTMLElement} */ (document.querySelector(".view-header"));
    const scroller = /** @type {HTMLElement} */ (document.querySelector(".view-scroll-content:not([hidden])"));
    scroller.scrollTo = vi.fn();
    await fireEvent.input(within(toolbar).getByPlaceholderText("Search Skills, or paste a GitHub link"), { target: { value: "p" } });
    // The list may be scrolled, and what is found starts at its top.
    expect(scroller.scrollTo).toHaveBeenCalledWith({ top: 0 });
    await fireEvent.click(screen.getByRole("button", { name: "Publishers" }));
    expect(within(toolbar).getAllByRole("textbox")).toHaveLength(1);
    expect(within(toolbar).getByPlaceholderText("Search people and organizations")).toHaveValue("");
    await fireEvent.click(screen.getByRole("button", { name: "Skills" }));
    expect(within(toolbar).getByRole("textbox")).toHaveValue("p");
  });

  it("waits for a pause in typing before searching", async () => {
    vi.useFakeTimers();
    await openSkills();
    for (const value of ["p", "pd", "pdf"]) {
      await fireEvent.input(field(), { target: { value } });
      await vi.advanceTimersByTimeAsync(200);
    }
    expect(api.searchSkills).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(500);
    expect(api.searchSkills.mock.calls).toEqual([["pdf"]]);
    expect(screen.getByText("1.2K installs")).toBeInTheDocument();
  });

  it("never sends an address to the search service", async () => {
    vi.useFakeTimers();
    await openSkills();
    for (const value of ["https:", "https://github.com/me", "github.com/me/secret", "me/", "me/secret/", "me/secret?tab=readme", "/Users/me/My Project", "~/work", "'/Users/me/My Project'", "./My Project/a.md", "../a b/c", "file:///x", "see https://github.com/me/x", "me/secret"]) {
      await fireEvent.input(field(), { target: { value } });
      await vi.advanceTimersByTimeAsync(1000);
    }
    expect(api.searchSkills).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(api.openRepository).toHaveBeenCalledWith("me/secret", expect.any(Number));
  });

  it("ignores a download that was cancelled", async () => {
    /** @type {(value: any) => void} */
    let finish = () => {};
    api.openRepository.mockReturnValue(new Promise((resolve) => { finish = resolve; }));
    await openSkills();
    await openAddress("openai/skills");
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(api.cancelOpening.mock.calls.at(-1)?.[0]).toBeGreaterThan(api.openRepository.mock.calls[0][1]);
    finish(listing);
    await Promise.resolve();
    expect(catalogButton("frontend-design")).toBeInTheDocument();
    expect(screen.queryByText("Work with PDF files")).not.toBeInTheDocument();
  });

  it("explains errors in plain words", async () => {
    api.openRepository.mockRejectedValue("no_skills");
    await openSkills();
    await openAddress("openai/skills");
    expect(await screen.findByText(/This repository has no Skills/)).toBeInTheDocument();
  });

  it("opens the chosen search result over the results", async () => {
    await openSkills();
    await fireEvent.input(field(), { target: { value: "pdf" } });
    await fireEvent.submit(/** @type {HTMLElement} */ (field().closest("form")));
    await fireEvent.click(await screen.findByRole("button", { name: "pdf a/b" }));
    expect(api.openRepository).toHaveBeenCalledWith("https://skills.sh/a/b/pdf", expect.any(Number));
    expect(await screen.findByRole("dialog", { name: "pdf" })).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByText("1.2K installs")).toBeInTheDocument();
  });

  it("opens a repository as a page and its Skills by folder", async () => {
    await openSkills();
    await openAddress("anthropics/skills");
    const rows = await screen.findAllByRole("button", { name: /Work with PDF files/ });
    await fireEvent.click(rows[1]);
    expect(api.openRepository).toHaveBeenLastCalledWith("https://github.com/a/b/tree/HEAD/old/pdf", expect.any(Number));
    await fireEvent.click(await screen.findByRole("button", { name: "Close (Esc)" }));
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(catalogButton("frontend-design")).toBeInTheDocument();
  });

  it("opens a pasted link to one Skill directly", async () => {
    await openSkills();
    await fireEvent.input(field(), { target: { value: "https://github.com/a/b/tree/main/skills/pdf" } });
    await fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(await screen.findByRole("dialog", { name: "pdf" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "a/b" })).not.toBeInTheDocument();
  });

  it("adds to the shared folder and marks the Skill", async () => {
    const add = await openAdd();
    expect(screen.getByText(/Claude Code cannot read it/)).toBeInTheDocument();
    expect(screen.getByText("Scripts or programs: 1")).toBeInTheDocument();
    expect(screen.getByText("~/skills/pdf")).toBeInTheDocument();
    skillsApi.scanSkillInventory.mockResolvedValue({ skills: [{ name: "pdf" }] });
    await fireEvent.click(add);
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "generic", root: shared.root }]);
    expect(await screen.findByText("Installed in Shared folder")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(await screen.findByText("Installed")).toBeInTheDocument();
    expect(get(activeView)).toBe("discover");
  });

  it("opens the added Skill without leaving the page", async () => {
    await fireEvent.click(await openAdd());
    await fireEvent.click(await screen.findByRole("button", { name: "View" }));
    expect(get(activeView)).toBe("discover");
    expect(get(requestedSkill)).toMatchObject({ path: "/home/.agents/skills/pdf", name: "pdf" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("returns to the add window after reading the files", async () => {
    await openAdd();
    await fireEvent.click(screen.getByRole("button", { name: "View" }));
    await fireEvent.click(within(await screen.findByRole("dialog", { name: "pdf" })).getByRole("button", { name: "Close (Esc)" }));
    expect(await screen.findByRole("dialog", { name: "Install “pdf”" })).toBeInTheDocument();
    await fireEvent.click(await screen.findByRole("button", { name: "View" }));
    await fireEvent.click(await within(await screen.findByRole("dialog", { name: "pdf" })).findByRole("button", { name: "Install" }));
    expect(await screen.findByRole("dialog", { name: "Install “pdf”" })).toBeInTheDocument();
  });

  it("adds only to the selected agents", async () => {
    const add = await openAdd();
    await fireEvent.click(screen.getByRole("radio", { name: /Selected agents/ }));
    expect(add).toBeDisabled();
    await fireEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
    await fireEvent.click(add);
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "codex", root: codex.root }]);
  });

  it("does not offer to replace a skill with the same name", async () => {
    const taken = [{ path: "/home/.agents/skills/pdf", copy: "different" }];
    api.inspectSkill.mockResolvedValue(detail({ places: [{ ...shared, existing: taken }] }));
    expect(await openAdd()).toBeDisabled();
    expect(screen.getByText("Shared folder has a different Skill with this name")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Compare" }));
    expect(await screen.findByRole("combobox", { name: /left/i })).toHaveValue(taken[0].path);
  });

  it("lists the members of an agent under it and installs into the chosen ones", async () => {
    const member = (/** @type {string} */ agent, /** @type {string} */ id) => ({ address: `${agent}:${id}`, name: id, is_agent: false,
      tool: { id: `${agent}:${id}`, name: `${agent} · ${id}`, detected: true } });
    tools.set([
      { id: "hermes-agent", name: "Hermes Agent", detected: true, members: [{ address: "hermes-agent", name: "default", is_agent: true, tool: null }, member("hermes-agent", "coder")] },
      { id: "openclaw", name: "OpenClaw", detected: true, members: [member("openclaw", "main")] },
    ]);
    const places = ["hermes-agent:coder", "openclaw:main", "openclaw", "hermes-agent"].map((id) => ({ id, root: `/home/${id}`, existing: [] }));
    api.inspectSkill.mockResolvedValue(detail({ places: [shared, ...places] }));
    const add = await openAdd();
    await fireEvent.click(screen.getByRole("radio", { name: /Selected agents/ }));
    expect(screen.getAllByRole("checkbox").map((box) => [box.getAttribute("aria-label"), box.closest("label")?.textContent?.trim()])).toEqual([
      ["Hermes Agent · Default", "Default"], ["hermes-agent · coder", "coder"],
      ["OpenClaw · All members", "All members"], ["openclaw · main", "main"],
    ]);
    await fireEvent.click(screen.getByRole("checkbox", { name: "hermes-agent · coder" }));
    await fireEvent.click(screen.getByRole("checkbox", { name: "OpenClaw · All members" }));
    await fireEvent.click(add);
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "hermes-agent:coder", root: "/home/hermes-agent:coder" }, { id: "openclaw", root: "/home/openclaw" }]);
  });

  it("reports a place that failed without hiding the ones that worked", async () => {
    api.addSkill.mockResolvedValue([
      { id: "claude-code", path: "/home/.claude/skills/pdf", error: null },
      { id: "codex", path: null, error: "skill_exists" },
    ]);
    const add = await openAdd();
    await fireEvent.click(screen.getByRole("radio", { name: /Selected agents/ }));
    await fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
    await fireEvent.click(add);
    expect(await screen.findByText("Installed in Claude Code")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Codex: A Skill with this name is already here.");
  });

  it("says when a Skill is no longer in its repository", async () => {
    api.openRepository.mockResolvedValue({ ...listing, cached: true });
    await openSkills();
    await fireEvent.click(catalogButton("pdf"));
    expect(await within(await screen.findByRole("dialog")).findByText(/found/i)).toBeInTheDocument();
  });
});

describe("Discover rules", () => {
  it("tells addresses from search words", () => {
    for (const text of ["a/b", "https://github.com/a/b", "github.com/a", "git@github.com:a/b", "skills.sh/a/b/c", "http:"]) {
      expect(isAddress(text), text).toBe(true);
    }
    for (const text of ["pdf", "react best practices", "ci/cd pipelines", "c++"]) expect(isAddress(text), text).toBe(false);
  });

  it("builds GitHub links for branches and folders", () => {
    expect(githubUrl("a/b")).toBe("https://github.com/a/b");
    expect(githubUrl("a/b", "HEAD", "skills/my skill")).toBe("https://github.com/a/b/tree/HEAD/skills/my%20skill");
    expect(githubUrl("a/b", "dev")).toBe("https://github.com/a/b/tree/dev");
  });

  it("lists the main document first and folders last", () => {
    const files = ["LICENSE", "SKILL.md", "a/b/c.md", "a/z.md"].map((path) => ({ path, script: false }));
    expect(fileRows(files, "SKILL.md", {}).map((row) => `${row.depth}${row.label}`)).toEqual(["0SKILL.md", "0LICENSE", "0a", "1z.md", "1b", "2c.md"]);
    expect(fileRows(files, "", { a: true })).toHaveLength(3);
    const many = Array.from({ length: 40_000 }, (_, i) => ({ path: `d${i % 200}/${i}.md`, script: false }));
    expect(fileRows(many, "SKILL.md", {})).toHaveLength(200);
    expect(fileRows(many, "d3/3.md", {})).toHaveLength(400);
  });

  it("lists a folder seen from two places once", () => {
    const copy = { path: "/x/pdf", copy: "same" };
    expect(existingCopies([{ id: "a", existing: [copy] }, { id: "b", existing: [copy] }])).toEqual([{ ...copy, place: "a" }]);
  });

  it("shows the text of an image instead of loading it", () => {
    const html = renderSafeMarkdown("![logo](https://evil.dev/track.png) and [![x](https://evil.dev/y.png)](https://a.dev)", { images: false });
    expect(html).not.toContain("<img");
    expect(html).toContain("logo");
  });
});
