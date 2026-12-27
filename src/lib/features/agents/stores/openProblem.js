// Purpose: Take the user to where one problem can be fixed.
import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/index.js";
import { requestedSkill } from "$lib/features/skills/index.js";
import { activeToolId, activeView, loadTools, pendingSubTab } from "$lib/features/tools/index.js";

/** Several versions of one skill, side by side. @param {any} problem */
export function compareCopies(problem) {
  requestedSkill.set({ path: problem.path, name: problem.skill, tab: "install", action: "compare" });
}

/** @param {any} problem */
export function openProblem(problem) {
  const [toolId] = problem.toolIds;
  if (problem.kind === "different_copies") compareCopies(problem);
  else if (problem.kind === "broken_link") {
    requestedSkill.set({ path: problem.path, name: problem.skill, tab: "install", action: "" });
  } else if (problem.kind === "rules") {
    pendingSubTab.set("default");
    activeView.set("rules");
  } else if (problem.kind.startsWith("config_")) {
    activeToolId.set(toolId);
    activeSettingsTab.set("tools");
    focusedSettingsToolId.set(toolId);
    activeView.set("settings");
    void loadTools().catch(() => {});
  } else {
    activeToolId.set(toolId);
    const config = problem.view === "config";
    pendingSubTab.set(config ? "config" : "tool");
    activeView.set(problem.kind === "hooks" || config ? "agents" : problem.view);
  }
}
