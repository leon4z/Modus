// Purpose: Keep the last home page contents, so returning to it shows them at once.

/** @typedef {{ managedKey: string, data: any, skills: any[], ruleTargets: any[] }} Snapshot */

/** @type {Snapshot | null} */
let snapshot = null;

/** Only fits while the same agents are managed. @param {string} managedKey */
export function homeSnapshot(managedKey) {
  return snapshot?.managedKey === managedKey ? snapshot : null;
}

/** @param {Snapshot | null} next */
export function keepHomeSnapshot(next) {
  snapshot = next;
}
