// Purpose: Read what every managed agent has and what may be wrong with it.
import { invoke } from "$lib/shared/api/invoke.js";
import { getManagedRulesState } from "$lib/features/rules/index.js";
import { getSkillInventory } from "$lib/features/skills/index.js";

export async function getDashboard() {
  return invoke("get_dashboard");
}

/** A failed scan reports nothing rather than guessing. @param {boolean} force */
export async function scanProblemSources(force) {
  const [inventory, rules] = await Promise.all([
    getSkillInventory({ force, ttl: 0 }).catch(() => null),
    getManagedRulesState().catch(() => null),
  ]);
  return { skills: inventory?.skills || [], ruleTargets: rules?.targets || [] };
}
