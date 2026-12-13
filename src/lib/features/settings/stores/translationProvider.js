// Purpose: Share translation provider availability between Settings and Markdown viewers.
import { writable } from "svelte/store";
import { getTranslationProviderConfig } from "$lib/features/settings/api/settings.js";

/** @typedef {{ strategy: string, services: string[] }} OnlineTranslation */
export function defaultTranslationProviderState() {
  return {
    enabled: true,
    mode: "system",
    online: { strategy: "priority", services: ["google", "mymemory"] },
    provider: "openai-compatible",
    baseUrl: "https://api.openai.com/v1",
    model: "",
    apiKeyConfigured: false,
  };
}

/** @param {any} value */
export function normalizeTranslationProviderState(value) {
  const provider = String(value?.provider || "openai-compatible").trim().toLowerCase();
  return {
    ...defaultTranslationProviderState(),
    ...(value || {}),
    enabled: value?.enabled === true,
    online: value?.online ?? defaultTranslationProviderState().online,
    mode: value?.mode === "system" || value?.mode === "free-online" ? value.mode : "ai",
    provider: provider === "cc-router" || provider === "anthropic" || provider === "anthropic-compatible"
      ? "anthropic-messages"
      : provider || "openai-compatible",
    baseUrl: String(value?.baseUrl || value?.base_url || "https://api.openai.com/v1"),
    model: String(value?.model || ""),
    apiKeyConfigured: value?.apiKeyConfigured === true || value?.api_key_configured === true,
  };
}

// Keep the action hidden until the persisted choice (including a prior opt-out) is known.
export const translationProviderState = writable({ ...defaultTranslationProviderState(), enabled: false });

/** @param {unknown} error */
export function translationErrorKey(error) {
  switch (String(error)) {
    case "system_unavailable":
      return "settings.translation.packs.unavailable";
    case "system_unsupported":
    case "system_not_ready":
    case "system_busy":
    case "system_cancelled":
    case "system_failed":
    case "online_invalid":
    case "online_unavailable":
    case "translation_incomplete":
    case "translation_mode_changed":
      return "settings.translation." + String(error);
    default:
      return "";
  }
}

/** @param {any} value */
export function setTranslationProviderState(value) {
  const next = normalizeTranslationProviderState(value);
  translationProviderState.set(next);
  return next;
}

export async function refreshTranslationProviderState() {
  const next = await getTranslationProviderConfig();
  return setTranslationProviderState(next);
}
