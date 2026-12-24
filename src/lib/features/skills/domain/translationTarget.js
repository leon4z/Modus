// Purpose: Pick the reading language, so one click translates a document.

/**
 * Chinese documents become English and everything else becomes Chinese.
 * Code, links and the YAML header are often English in Chinese documents, so they do not count
 * unless nothing else is left.
 * @param {string} markdown
 * @returns {"zh-CN" | "en"}
 */
export function translationTargetFor(markdown) {
  const text = String(markdown ?? "");
  const prose = text
    .replace(/^\uFEFF?---\r?\n[\s\S]*?\r?\n---(?=\r?\n|$)/, " ")
    .replace(/^[ \t]*(```|~~~)[\s\S]*?^[ \t]*\1.*$/gm, " ")
    .replace(/`[^`\n]*`/g, " ")
    .replace(/https?:\/\/[^\s)>]+|\]\([^)\n]*\)|<[^>\n]+>/g, " ");
  const count = (/** @type {string} */ value) => ({
    han: value.match(/\p{Script=Han}/gu)?.length ?? 0,
    // Kana marks Japanese, which shares its characters with Chinese.
    kana: value.match(/[\p{Script=Hiragana}\p{Script=Katakana}]/gu)?.length ?? 0,
    words: value.match(/[A-Za-z]+/g)?.length ?? 0,
  });
  let { han, kana, words } = count(prose);
  if (!han && !words) ({ han, kana, words } = count(text));
  return han > words && kana * 5 < han ? "en" : "zh-CN";
}
