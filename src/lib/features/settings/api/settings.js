// Purpose: Keep general application settings command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";
import { Channel } from "@tauri-apps/api/core";

export async function isInitialized() {
  return invoke("is_initialized");
}

export async function getLanguage() {
  return invoke("get_language");
}

/**
 * @param {string} lang
 */
export async function setLanguage(lang) {
  return invoke("set_language", { lang });
}

export async function getTheme() {
  return invoke("get_theme");
}

export async function getRuntimeInfo() {
  return invoke("get_runtime_info");
}

/**
 * @param {string} theme - "light", "dark", or "system"
 */
export async function setTheme(theme) {
  return invoke("set_theme", { theme });
}

export async function getUiScale() {
  return invoke("get_ui_scale");
}

/**
 * @param {string} scale - "small", "standard", "large", or "xlarge"
 */
export async function setUiScale(scale) {
  return invoke("set_ui_scale", { scale });
}

export async function getUsageCountEnabled() {
  return invoke("get_usage_count_enabled");
}

/**
 * @param {boolean} enabled
 */
export async function setUsageCountEnabled(enabled) {
  return invoke("set_usage_count_enabled", { enabled });
}

/** The backend decides whether anything is sent: at most once a day, and only the version. */
export async function sendUsageCount() {
  return invoke("send_usage_count");
}

/** @typedef {{ available: boolean, name: string, path: string | null, found: boolean, skill: boolean }} CommandLine */

/** @returns {Promise<CommandLine>} */
export async function getCommandLine() {
  return invoke("get_command_line");
}

/** Adds the command and its Skill. @returns {Promise<{ state: CommandLine, not_linked: string[] }>} */
export async function installCommandLine() {
  return invoke("install_command_line");
}

/** @returns {Promise<CommandLine>} */
export async function uninstallCommandLine() {
  return invoke("uninstall_command_line");
}

/** Where a config file that could not be read was copied to, or null. */
export async function getDamagedConfigCopy() {
  return invoke("get_damaged_config_copy");
}

export async function getSkillPerformanceDiagnosticsEnabled() {
  return getModulePerformanceDiagnosticsEnabled();
}

/**
 * @param {boolean} enabled
 */
export async function setSkillPerformanceDiagnosticsEnabled(enabled) {
  return setModulePerformanceDiagnosticsEnabled(enabled);
}

export async function getModulePerformanceDiagnosticsEnabled() {
  return invoke("get_module_performance_diagnostics_enabled");
}

/**
 * @param {boolean} enabled
 */
export async function setModulePerformanceDiagnosticsEnabled(enabled) {
  return invoke("set_module_performance_diagnostics_enabled", { enabled });
}

export async function getTranslationProviderConfig() {
  return invoke("get_translation_provider_config");
}

/**
 * @param {{ enabled?: boolean, mode: string, online?: { strategy: string, services: string[] }, provider?: string, baseUrl?: string, model?: string }} config
 */
export async function setTranslationProviderConfig(config) {
  return invoke("set_translation_provider_config", { config });
}

/**
 * @param {string} apiKey
 */
export async function setTranslationApiKey(apiKey) {
  return invoke("set_translation_api_key", { apiKey });
}

export async function clearTranslationApiKey() {
  return invoke("clear_translation_api_key");
}

export async function getSystemTranslationStatus() {
  return invoke("translation_system_status");
}

/** @param {string} expectedMode @param {(stage: string) => void} [onStage] */
export async function testTranslationProvider(expectedMode, onStage) {
  return invoke("test_translation_provider", { expectedMode, onStage: new Channel(onStage) });
}

/** @param {{ strategy: string, services: string[] }} online */
export async function getOnlineTranslationStatus(online) {
  return invoke("translation_online_status", { online });
}

/** @param {{ strategy: string, services: string[] }} online @param {string | null} service */
export async function checkOnlineTranslationServices(online, service) {
  return invoke("check_online_translation_services", { online, service });
}
