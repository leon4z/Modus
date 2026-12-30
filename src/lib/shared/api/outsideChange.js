// Purpose: Notice changes made by the `modus` command line while the app is open.
import { invoke } from "$lib/shared/api/invoke.js";

/** Differs after each change. @returns {Promise<string>} */
export async function lastOutsideChange() {
  return invoke("last_outside_change");
}
