// Purpose: Keep the last overview of all agents, so Home and Agents show the same problems at once.

/** @typedef {{ managedKey: string, data: any, skills: any[], ruleTargets: any[] }} Overview */

/** @type {Overview | null} */
let last = null;

/** Only fits while the same agents are managed. @param {string} managedKey */
export function lastOverview(managedKey) {
  return last?.managedKey === managedKey ? last : null;
}

/** @param {Overview | null} next */
export function keepOverview(next) {
  last = next;
}
