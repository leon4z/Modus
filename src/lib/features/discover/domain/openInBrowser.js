// Purpose: Open a web page outside Modus.

/** @param {string} url */
export async function openInBrowser(url) {
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url).catch(() => {});
}
