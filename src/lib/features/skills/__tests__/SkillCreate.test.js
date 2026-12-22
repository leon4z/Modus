import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { locale } from "$lib/shared/i18n/index.js";
import SkillCreate from "../components/SkillCreate.svelte";
import { skillDestinations, createLocalSkill } from "../api/skills.js";
import { skillSummary } from "../domain/skillDomain.js";

vi.mock("../api/skills.js", () => ({skillDestinations:vi.fn(), createLocalSkill:vi.fn()}));
const destinations = [{id:"generic",root:"/shared"},{id:"codex",root:"/codex"}];
beforeEach(() => {
  vi.resetAllMocks();
  locale.set("zh");
  vi.mocked(skillDestinations).mockResolvedValue(destinations);
});
afterEach(cleanup);

it.each(["generic","codex"])("preselects %s and preserves a draft after a conflict", async initialId => {
  const user = userEvent.setup();
  const onCreated = vi.fn();
  render(SkillCreate, {initialId, items:[], tools:[{id:"codex", name:"Codex"}], onCreated, onClose:vi.fn()});
  const root = initialId === "generic" ? "/shared" : "/codex";
  await user.type(screen.getByLabelText("技能名称"),"code-review");
  await user.type(screen.getByLabelText("描述"),'review: "changes"');
  expect(screen.getByText(root+"/code-review/SKILL.md")).toBeVisible();
  await user.click(screen.getByText("继续编辑"));
  expect(createLocalSkill).not.toHaveBeenCalled();
  vi.mocked(createLocalSkill).mockRejectedValueOnce("skill_exists");
  await user.click(screen.getByText("保存"));
  expect(await screen.findByRole("alert")).toHaveTextContent("同名技能");
  expect(createLocalSkill).toHaveBeenCalledWith(initialId,root,"code-review",expect.stringContaining('# code-review'));
  expect(onCreated).not.toHaveBeenCalled();
  await user.selectOptions(screen.getByRole("combobox"),initialId === "generic" ? "1" : "0");
  vi.mocked(createLocalSkill).mockResolvedValue("/elsewhere/code-review");
  await user.click(screen.getByText("保存"));
  expect(onCreated).toHaveBeenCalledWith("/elsewhere/code-review");
});

it("does not silently fall back to shared if a tool has no writable location",async () => {
  render(SkillCreate,{initialId:"readonly",tools:[],items:[],onClose:vi.fn(),onCreated:vi.fn()});
  await waitFor(() => expect(screen.getByRole("combobox")).toHaveValue("-1"));
  expect(screen.getByText("继续编辑")).toBeDisabled();
});

it("counts a direct reader and a link to the same source only once per tool", () => {
  const shared = {path:"/shared/demo",pathOrigin:"generic",status:"direct_read",contentHash:"a"};
  const item = {sharedSources:[shared],toolStatuses:[
    {toolId:"one",sources:[shared,{path:"/one/demo",symlinkTarget:shared.path,status:"variant_installed_symlink"}]},
    {toolId:"two",sources:[{path:"/two/demo",contentHash:"b",status:"variant_installed_copy"}]},
    {toolId:"three",sources:[{path:"/three/demo",status:"broken_symlink"}]},
  ]};
  expect(skillSummary(item)).toMatchObject({count:2,available:2,used:1,links:1,readers:1,different:true,issue:true});
  expect(skillSummary({...item,toolStatuses:[]})).toMatchObject({count:1,available:0,used:0});
});
