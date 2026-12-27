// Purpose: Write the request a user can hand to their agent to install a kit.

/** The address is where the author keeps the steps up to date. @param {import("./publishers.js").Kit} kit @param {string} locale */
export function kitRequest(kit, locale) {
  return locale === "zh"
    ? `请帮我安装 ${kit.name}。先阅读作者的安装说明：${kit.url}\n告诉我它会安装哪些内容、改动哪些文件，等我确认后再执行。`
    : `Please install ${kit.name} for me. Read the author's instructions first: ${kit.url}\nTell me what it installs and which files it changes, and wait for my OK before you run anything.`;
}
