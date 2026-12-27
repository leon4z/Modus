// Purpose: Public entry for the Skills frontend feature.
export { default as SkillsModule } from "./components/SkillsModule.svelte";
export { default as SkillChangeConfirmationPreview } from "./components/SkillChangeConfirmationPreview.svelte";
export { default as SkillDialog } from "./components/SkillDialog.svelte";
export { default as DocumentView } from "./components/DocumentView.svelte";
export { default as SkillCompare } from "./components/SkillCompare.svelte";
export * from "./api/skills.js";
export * from "./api/translateText.js";
export * from "./domain/skillDomain.js";
export * from "./domain/translationTarget.js";
export * from "./queries/skillInventoryQuery.js";
export * from "./stores/requestedSkill.js";
