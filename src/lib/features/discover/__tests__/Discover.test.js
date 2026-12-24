import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  searchSkills: vi.fn(), openRepository: vi.fn(), cancelOpening: vi.fn(), inspectSkill: vi.fn(), readRemoteFile: vi.fn(), addSkill: vi.fn(),
}));
const opener = vi.hoisted(() => ({ openUrl: vi.fn() }));

vi.mock("$lib/features/discover/api/discover.js", () => api);
vi.mock("@tauri-apps/plugin-opener", () => opener);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import DiscoverModule from "$lib/features/discover/components/DiscoverModule.svelte";
import { existingCopies, fileRows, githubUrl, isAddress } from "$lib/features/discover/domain/discover.js";
import { requestedSkill } from "$lib/features/skills/index.js";
import { activeView, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";
import { renderSafeMarkdown } from "$lib/shared/utils/markdown.js";

const pdf = { folder: "skills/pdf", name: "pdf", description: "Work with PDF files", copy: "none" };
const listing = { id: 7, repo: "a/b", branch: "HEAD", picked: null, skills: [pdf, { ...pdf, folder: "old/pdf", copy: "different" }] };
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
    api.openRepository.mockResolvedValue(listing);
    api.cancelOpening.mockResolvedValue(null);
    api.inspectSkill.mockResolvedValue(detail());
    api.readRemoteFile.mockResolvedValue("# Hello");
    api.addSkill.mockImplementation(async (_id, _folder, targets) =>
      targets.map((/** @type {any} */ target) => ({ id: target.id, path: `${target.root}/pdf`, error: null })));
  });
  afterEach(cleanup);

  const field = () => screen.getByRole("textbox", { name: "Search Skills, or paste a GitHub link" });

  async function openSkill() {
    render(DiscoverModule);
    await fireEvent.click(screen.getByRole("button", { name: /anthropics\/skills/ }));
    await fireEvent.click((await screen.findAllByRole("button", { name: /Work with PDF files/ }))[0]);
    return screen.findByRole("button", { name: "Add" });
  }

  it("sends nothing until something is searched or opened", () => {
    render(DiscoverModule);
    expect(screen.getByText("Featured repositories")).toBeInTheDocument();
    expect(api.searchSkills).not.toHaveBeenCalled();
    expect(api.openRepository).not.toHaveBeenCalled();
  });

  it("waits for a pause in typing before searching", async () => {
    vi.useFakeTimers();
    render(DiscoverModule);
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
    render(DiscoverModule);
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
    render(DiscoverModule);
    await fireEvent.click(screen.getByRole("button", { name: /openai\/skills/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(api.cancelOpening.mock.calls[0][0]).toBeGreaterThan(api.openRepository.mock.calls[0][1]);
    finish(listing);
    await Promise.resolve();
    expect(await screen.findByText("Featured repositories")).toBeInTheDocument();
    expect(screen.queryByText("Work with PDF files")).not.toBeInTheDocument();
  });

  it("explains errors in plain words", async () => {
    api.openRepository.mockRejectedValue("no_skills");
    render(DiscoverModule);
    await fireEvent.click(screen.getByRole("button", { name: /openai\/skills/ }));
    expect(await screen.findByText(/This repository has no Skills/)).toBeInTheDocument();
  });

  it("opens the chosen search result directly and returns to the results", async () => {
    api.openRepository.mockResolvedValue({ ...listing, picked: "skills/pdf" });
    render(DiscoverModule);
    await fireEvent.input(field(), { target: { value: "pdf" } });
    await fireEvent.submit(/** @type {HTMLElement} */ (field().closest("form")));
    await fireEvent.click(await screen.findByRole("button", { name: /1\.2K installs/ }));
    expect(api.openRepository).toHaveBeenCalledWith("https://skills.sh/a/b/pdf", expect.any(Number));
    expect(await screen.findByRole("heading", { name: "pdf" })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByText("1.2K installs")).toBeInTheDocument();
  });

  it("adds to the shared folder and leads to the Skills page", async () => {
    const add = await openSkill();
    expect(screen.getByText(/Claude Code cannot read it/)).toBeInTheDocument();
    expect(screen.getByText("Scripts or programs: 1")).toBeInTheDocument();
    await fireEvent.click(add);
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "generic", root: shared.root }]);
    await fireEvent.click(await screen.findByRole("button", { name: "View in Skills" }));
    expect(get(activeView)).toBe("skills");
    expect(get(requestedSkill)).toMatchObject({ path: "/home/.agents/skills/pdf", name: "pdf" });
  });

  it("marks the skill that was added even after another one is opened", async () => {
    /** @type {(value: any) => void} */
    let finish = () => {};
    api.addSkill.mockReturnValue(new Promise((resolve) => { finish = resolve; }));
    await fireEvent.click(await openSkill());
    await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    finish([{ id: "generic", path: "/home/.agents/skills/pdf", error: null }]);
    const rows = await screen.findAllByRole("button", { name: /Work with PDF files/ });
    await waitFor(() => expect(rows[0]).toHaveTextContent("Added"));
    expect(rows[1]).not.toHaveTextContent("Added");
  });

  it("adds only to the selected agents", async () => {
    const add = await openSkill();
    await fireEvent.click(screen.getByRole("radio", { name: /Selected agents/ }));
    expect(add).toBeDisabled();
    await fireEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
    await fireEvent.click(add);
    expect(api.addSkill).toHaveBeenCalledWith(7, "skills/pdf", [{ id: "codex", root: codex.root }]);
  });

  it("does not offer to replace a skill with the same name", async () => {
    const taken = [{ path: "/home/.agents/skills/pdf", copy: "different" }];
    api.inspectSkill.mockResolvedValue(detail({ places: [{ ...shared, existing: taken }] }));
    expect(await openSkill()).toBeDisabled();
    expect(screen.getByText("Shared folder has a different Skill with this name")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Compare" }));
    expect(within(screen.getByRole("dialog")).getByRole("combobox", { name: /left/i })).toHaveValue(taken[0].path);
  });

  it("reports a place that failed without hiding the ones that worked", async () => {
    api.addSkill.mockResolvedValue([
      { id: "claude-code", path: "/home/.claude/skills/pdf", error: null },
      { id: "codex", path: null, error: "skill_exists" },
    ]);
    const add = await openSkill();
    await fireEvent.click(screen.getByRole("radio", { name: /Selected agents/ }));
    await fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
    await fireEvent.click(add);
    expect(await screen.findByText("Added to Claude Code")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Codex: A Skill with this name is already here.");
  });

  it("offers to download again when the repository is no longer open", async () => {
    api.inspectSkill.mockRejectedValue("closed");
    render(DiscoverModule);
    await fireEvent.click(screen.getByRole("button", { name: /anthropics\/skills/ }));
    await fireEvent.click((await screen.findAllByRole("button", { name: /Work with PDF files/ }))[0]);
    await fireEvent.click(await screen.findByRole("button", { name: "Open again" }));
    await waitFor(() => expect(api.openRepository).toHaveBeenCalledTimes(2));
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
