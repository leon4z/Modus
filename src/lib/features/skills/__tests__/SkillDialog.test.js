import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ scanSkillInventory: vi.fn() }));
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), ...api }));
vi.mock("$lib/features/skills/components/SkillViewer.svelte", async () => {
  const mod = await import("../../../../test/stubs/SkillViewerStub.svelte");
  return { default: mod.default };
});

import SkillDialog from "$lib/features/skills/components/SkillDialog.svelte";
import { invalidateSkillInventory, requestedSkill } from "$lib/features/skills/index.js";
import { managedToolIds, tools } from "$lib/features/tools/index.js";

const path = "/home/.claude/skills/tidy";
const tidy = { name: "tidy", tool_statuses: [{ tool_id: "claude-code", status: "variant_installed_file", path }] };

beforeEach(() => {
  vi.resetAllMocks();
  invalidateSkillInventory();
  requestedSkill.set(null);
  tools.set([{ id: "claude-code", name: "Claude Code", detected: true }]);
  managedToolIds.set(["claude-code"]);
  api.scanSkillInventory.mockResolvedValue({ skills: [tidy] });
});
afterEach(cleanup);

it("opens the requested Skill where the user is and reports when it closes", async () => {
  const onClosed = vi.fn();
  render(SkillDialog, { onClosed, onMissing: vi.fn() });
  expect(api.scanSkillInventory).not.toHaveBeenCalled();
  requestedSkill.set({ path, name: "tidy", tab: "content", action: "" });
  expect(await screen.findByTestId("skill-viewer-stub")).toHaveAttribute("data-skill-path", path);
  await fireEvent.click(screen.getByTestId("skill-viewer-stub-close"));
  expect(screen.queryByTestId("skill-viewer-stub")).not.toBeInTheDocument();
  expect(onClosed).toHaveBeenCalledWith(false);

  requestedSkill.set({ path, name: "tidy", tab: "install", action: "" });
  await fireEvent.click(await screen.findByTestId("skill-viewer-stub-change"));
  await fireEvent.click(screen.getByTestId("skill-viewer-stub-close"));
  expect(onClosed).toHaveBeenLastCalledWith(true);
});

it("says so when the Skill no longer exists", async () => {
  const onMissing = vi.fn();
  render(SkillDialog, { onClosed: vi.fn(), onMissing });
  requestedSkill.set({ path: "/gone", name: "gone", tab: "content", action: "" });
  await waitFor(() => expect(onMissing).toHaveBeenCalled());
  expect(screen.queryByTestId("skill-viewer-stub")).not.toBeInTheDocument();
});

it("keeps the open Skill when another one is requested", async () => {
  const other = "/home/.claude/skills/other";
  api.scanSkillInventory.mockResolvedValue({ skills: [tidy, { name: "other", tool_statuses: [{ ...tidy.tool_statuses[0], path: other }] }] });
  render(SkillDialog, { onClosed: vi.fn(), onMissing: vi.fn() });
  requestedSkill.set({ path, name: "tidy", tab: "content", action: "" });
  await screen.findByTestId("skill-viewer-stub");
  requestedSkill.set({ path: other, name: "other", tab: "content", action: "" });
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(screen.getByTestId("skill-viewer-stub")).toHaveAttribute("data-skill-path", path);
});

it("reports a removal that arrives after the viewer has closed", async () => {
  const onClosed = vi.fn();
  render(SkillDialog, { onClosed, onMissing: vi.fn() });
  requestedSkill.set({ path, name: "tidy", tab: "install", action: "" });
  await fireEvent.click(await screen.findByTestId("skill-viewer-stub-remove"));
  await waitFor(() => expect(onClosed.mock.calls).toEqual([[false], [true]]));
});
