// Purpose: Sort rule targets by what they need from the user, for the Rules page and the home page.

/** Targets Modus cannot write or place on its own. @param {any} target */
export function isRuleIssueException(target) {
  return target.issue === "exception" || target.can_write === false;
}

/** The backend decides what a target needs. @param {any[] | null | undefined} targets */
export function classifyRuleIssues(targets) {
  /** @param {string} issue */
  const having = (issue) => (targets || []).filter((target) => target.issue === issue);
  return { changes: having("change"), creates: having("create"), exceptions: having("exception") };
}
