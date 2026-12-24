// Purpose: Keep the commands for finding and adding skills in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @param {string} query */
export async function searchSkills(query) {
  return invoke("discover_search", { query });
}

/** @param {string} address @param {number} request Higher than in every earlier call. */
export async function openRepository(address, request) {
  return invoke("discover_open", { address, request });
}

/** Stops the downloads of all earlier requests. @param {number} request */
export async function cancelOpening(request) {
  return invoke("discover_cancel", { request });
}

/** @param {number} id @param {string} folder */
export async function inspectSkill(id, folder) {
  return invoke("discover_skill", { id, folder });
}

/** @param {number} id @param {string} folder @param {string} file */
export async function readRemoteFile(id, folder, file) {
  return invoke("discover_read", { id, folder, file });
}

/** @param {number} id @param {string} folder @param {{ id: string, root: string }[]} targets */
export async function addSkill(id, folder, targets) {
  return invoke("discover_add", { id, folder, targets });
}
