// Purpose: Decide which rule targets need the user, for the Rules page and the home page.

/** Targets Modus cannot write or place on its own. @param {any} target */
export function isRuleIssueException(target) {
  return target.classification === "unresolved" || target.can_write === false;
}

/**
 * The scan compares the managed section for each tool, including shared files.
 * A different source fingerprint alone cannot tell us which files need a write.
 * @param {any[] | null | undefined} targets
 */
export function classifyRuleIssues(targets) {
  /** @type {{ changes: any[], creates: any[], exceptions: any[] }} */
  const issues = { changes: [], creates: [], exceptions: [] };
  for (const target of targets || []) {
    if (!["requires_sync", "drifted", "unresolved"].includes(target.classification)) continue;
    if (isRuleIssueException(target)) issues.exceptions.push(target);
    else if (target.reason === "file_missing") issues.creates.push(target);
    else issues.changes.push(target);
  }
  return issues;
}
