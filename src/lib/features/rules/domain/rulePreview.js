/** @param {any} t @param {any} p */
export function impactLines(t, p) {
  const lines = (p?.warnings || []).map((/** @type {string} */ key) => t("rules.preview." + key));
  lines.push(...(p?.managed_paths || []));
  if (p?.tools?.length > 1) lines.push(t("rules.preview.affected") + " · " + p.tools.join(", "));
  return lines;
}

/** @param {any} t @param {any} dialog @param {any} preview @param {{ identity?: string | null } | null} [opened] */
export async function confirmImpact(t, dialog, preview, opened = null) {
  // A cached body alone cannot distinguish a replacement with identical text.
  if (!preview?.revision || (opened && (!opened.identity || opened.identity !== preview.identity))) {
    throw "configuration_changed";
  }
  if (preview.blocked) throw t("rules.preview." + preview.blocked);
  if (!preview.warnings?.length) return true;
  return dialog.show({
    title: t("rules.preview.confirm"),
    preview: { message: preview.path, operationGuide: impactLines(t, preview), operationGuideTitle: t("rules.preview.details") },
    confirmLabel: t("rules.preview.proceed"),
  });
}
