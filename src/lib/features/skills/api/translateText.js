// Purpose: Translate a text with the service chosen in Settings.
import { get } from "svelte/store";
import { translationProviderState } from "$lib/features/settings/index.js";
import { translateMarkdown } from "./skills.js";
import { translationTargetFor } from "../domain/translationTarget.js";

/** @param {string} text */
export async function translateText(text) {
  const { mode, online } = get(translationProviderState);
  const result = await translateMarkdown(text, translationTargetFor(text), mode, mode === "free-online" ? online : undefined);
  return String(result?.content || "");
}
