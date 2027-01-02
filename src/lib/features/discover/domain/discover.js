// Purpose: Pure rules behind the Discover page.

/**
 * An address is opened, everything else is searched. Unfinished addresses and file paths count too,
 * so that they are never sent to the search service. The backend checks the same again.
 * @param {string} text
 */
export function isAddress(text) {
  const value = text.trim();
  return /^(["'`]*(~|\.{0,2}\/)|(https?|git|ssh|file):)|:\/\/|git@|github\.com|skills\.sh(\/|$)/i.test(value) || /^\S*[/\\]\S*$/.test(value);
}

/** @param {string} repo @param {string} [branch] @param {string} [folder] */
export function githubUrl(repo, branch = "HEAD", folder = "") {
  const base = `https://github.com/${repo}`;
  if (!folder && branch === "HEAD") return base;
  const path = [branch, folder].filter(Boolean).join("/").split("/").map(encodeURIComponent).join("/");
  return `${base}/tree/${path}`;
}

/** @param {string} repo @param {string} skill */
export function skillUrl(repo, skill) {
  return `https://skills.sh/${repo}/${encodeURIComponent(skill)}`;
}

/** @param {number} count @param {string} language */
export function formatInstalls(count, language) {
  return new Intl.NumberFormat(language, { notation: "compact", maximumFractionDigits: 1 }).format(count);
}

/**
 * Copies already on this Mac, listed once even when several places show the same folder.
 * @param {any[]} places
 */
export function existingCopies(places) {
  /** @type {Map<string, any>} */
  const copies = new Map();
  for (const place of places) {
    for (const copy of place.existing) {
      if (!copies.has(copy.path)) copies.set(copy.path, { ...copy, place: place.id });
    }
  }
  return [...copies.values()];
}

/** Error codes from the backend that have their own message. */
const KNOWN_ERRORS = new Set([
  "offline", "busy", "not_found", "not_a_link", "no_skills", "too_large", "unreadable", "closed",
  "not_text", "skill_exists", "unsafe_path", "member_gone", "member_linked",
]);

/** @param {unknown} cause */
export function errorKey(cause) {
  return KNOWN_ERRORS.has(String(cause)) ? `discover.error.${cause}` : "discover.error.other";
}
