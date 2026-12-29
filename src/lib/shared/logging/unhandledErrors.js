// Purpose: Note in the local log where the interface failed unexpectedly.
import { logAppEvent } from "$lib/shared/logging/appLogger.js";

const MAX_RECORDS = 20;

/**
 * Only the kind of error and the place in Modus's own code. The message stays out, because it can
 * quote any file Modus reads.
 * @param {any} error
 */
export function describeError(error) {
  const given = error?.name;
  const name = typeof given === "string" && /^[A-Za-z]{1,40}$/.test(given) ? given : typeof error;
  // The first line of a stack can repeat the message, so only names that look like our files count.
  const places = [...String(error?.stack ?? "").matchAll(/([\w.-]+\.(?:js|svelte))(?:\?[\w=&.-]*)?:(\d+):(\d+)\)?$/gm)];
  return [name, ...places.slice(0, 3).map(([, file, line, column]) => `${file}:${line}:${column}`)].join(" ");
}

export function recordUnhandledErrors() {
  const seen = new Set();
  /** @param {any} error */
  const record = (error) => {
    const message = describeError(error);
    if (seen.has(message) || seen.size >= MAX_RECORDS) return;
    seen.add(message);
    void logAppEvent({ level: "error", action: "app_unhandled_error", message });
  };
  // Events without an error are notices such as a delayed ResizeObserver.
  /** @param {ErrorEvent} event */
  const onError = (event) => { if (event.error) record(event.error); };
  /** @param {PromiseRejectionEvent} event */
  const onRejection = (event) => record(event.reason);
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  return () => {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
  };
}
