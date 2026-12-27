import { describe, expect, it } from "vitest";
import { CATALOG, CATEGORIES } from "$lib/features/discover/domain/catalog.js";
import { filterPublishers, publisherKinds, publisherOfSkill, publisherSkills, PUBLISHERS } from "$lib/features/discover/domain/publishers.js";
import { SERVERS } from "$lib/features/discover/domain/serverCatalog.js";

describe("the catalog", () => {
  it("has a purpose and both descriptions for every chosen Skill", () => {
    expect(new Set(CATALOG.map((row) => `${row.repo}/${row.skill}`)).size).toBe(CATALOG.length);
    for (const row of CATALOG) expect(CATEGORIES.includes(row.category) && row.zh && row.en, row.skill).toBeTruthy();
    for (const category of CATEGORIES) expect(CATALOG.some((row) => row.category === category), category).toBe(true);
  });

  it("gives every Skill exactly one publisher and every publisher something to show", () => {
    expect(CATALOG.filter((row) => !publisherOfSkill(row))).toEqual([]);
    expect(PUBLISHERS.filter((one) => !publisherKinds(one).length)).toEqual([]);
    expect(new Set(PUBLISHERS.map((one) => one.id)).size).toBe(PUBLISHERS.length);
    const known = new Set(SERVERS.map((server) => server.id));
    expect(PUBLISHERS.flatMap((one) => one.servers).filter((id) => !known.has(id))).toEqual([]);
  });

  it("does not credit a whole shared repository to one person", () => {
    expect(publisherOfSkill({ repo: "cursor/plugins", folder: "pstack/skills/unslop" })?.name).toBe("Lauren Tan");
    expect(publisherOfSkill({ repo: "cursor/plugins", folder: "teaching/skills/other" })).toBeUndefined();
    expect(publisherOfSkill({ repo: "openai/skills-extra", folder: "" })).toBeUndefined();
  });

  it("shows different purposes before a second one of the same", () => {
    const [anthropic] = filterPublishers("organization", "anthropic");
    const shown = publisherSkills(anthropic);
    expect(shown).toHaveLength(6);
    expect(new Set(shown.slice(0, 5).map((row) => row.category)).size).toBe(5);
  });
});
