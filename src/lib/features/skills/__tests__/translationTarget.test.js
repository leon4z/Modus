import { describe, expect, it } from "vitest";
import { translationTargetFor } from "../domain/translationTarget.js";

describe("translationTargetFor", () => {
  it.each([
    ["English prose", "# Review\n\nFind bugs and missing tests.", "zh-CN"],
    ["Chinese prose", "# 审查\n\n找出缺陷和缺失的测试。", "en"],
    ["Chinese with product names", "用 Claude Code 打开 SKILL.md，然后运行测试并说明结果。", "en"],
    ["Chinese around a long English code block", "先安装依赖，再运行：\n\n```bash\nnpm install && npm run build && npm test -- --watch false --reporter verbose\n```", "en"],
    ["English header on a Chinese body", "---\nname: demo\ndescription: Use when the user asks to review a change before merging it.\n---\n\n先读改动，再列问题。", "en"],
    ["English body with Chinese trigger words", "---\nname: demo\n---\n\nUse this skill when the user says 复述一下 or asks you to restate the goal before starting any work.", "zh-CN"],
    ["header only", "---\ndescription: 审查改动中的缺陷和回归风险，按严重程度列出\n---\n", "en"],
    ["Japanese", "変更を確認して、テストを実行してください。", "zh-CN"],
    ["empty", "", "zh-CN"],
  ])("handles %s", (_name, markdown, target) => {
    expect(translationTargetFor(markdown)).toBe(target);
  });
});
