// Purpose: Skills chosen by Modus, by what they are for. The command line reads the same list. They come with the app, so the page needs no
// download to show them. `scripts/check-discover-catalog.js` checks that they still exist.
import skills from "./skillCatalog.json" with { type: "json" };
import { githubUrl, skillUrl } from "./discover.js";

export const CATEGORIES = ["documents", "writing", "media", "design", "development", "quality", "deploy", "data", "workflow", "business"];

/**
 * `folder` is set when the repository has other skills with the same name.
 * @typedef {{ repo: string, skill: string, category: string, zh: string, en: string, folder: string }} CatalogSkill
 */

/** @type {CatalogSkill[]} */
export const CATALOG = skills;

/** @param {CatalogSkill} skill @param {string} language */
export function skillRow(skill, language) {
  return {
    ...skill, id: `${skill.repo}/${skill.skill}`, name: skill.skill, by: skill.repo, text: language === "zh" ? skill.zh : skill.en,
    address: skill.folder ? githubUrl(skill.repo, "HEAD", skill.folder) : skillUrl(skill.repo, skill.skill),
  };
}
