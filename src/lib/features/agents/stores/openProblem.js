// Purpose: Take the user to where one problem can be fixed.
import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/index.js";
import { requestedSkill } from "$lib/features/skills/index.js";
import { activeToolId, activeView, loadTools, pendingSubTab, selectPlace } from "$lib/features/tools/index.js";
import { locate } from "$lib/shared/utils/spotlight.js";

/** Several versions of one skill, side by side. @param {any} problem */
export function compareCopies(problem) {
  requestedSkill.set({ path: problem.path, name: problem.skill, tab: "install", action: "compare" });
}

/** @param {string} path @param {string} name */
export function openBrokenLink(path, name) {
  requestedSkill.set({ path, name, tab: "install", action: "" });
  locate("broken-link");
}

/** @param {any} problem */
export function openProblem(problem) {
  const [toolId] = problem.toolIds;
  if (problem.kind === "different_copies") compareCopies(problem);
  else if (problem.kind === "broken_link") openBrokenLink(problem.path, problem.skill);
  else if (problem.kind === "rules") {
    pendingSubTab.set("default");
    activeView.set("rules");
    locate("rule-issues");
  } else if (problem.kind.startsWith("config_")) {
    activeToolId.set(toolId);
    activeSettingsTab.set("tools");
    focusedSettingsToolId.set(toolId);
    activeView.set("settings");
    void loadTools().catch(() => {});
  } else {
    selectPlace(toolId);
    /** @type {Record<string, string>} */
    const marks = { hooks: "hook-problem", plugin_missing: "plugin-missing" };
    const mark = marks[problem.kind];
    const onAgentPage = mark || problem.view === "config";
    if (!onAgentPage) pendingSubTab.set("tool");
    activeView.set(onAgentPage ? "agents" : problem.view);
    locate(mark || problem.path);
  }
}
