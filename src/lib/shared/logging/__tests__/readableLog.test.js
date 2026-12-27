import { describe, expect, it } from "vitest";

import { readableLog } from "../readableLog.js";

/** A timestamp whose local time does not depend on where the test runs. @param {number} second */
const at = (second) => new Date(2026, 11, 27, 9, 5, second).toISOString();

describe("readableLog", () => {
  it("shows the newest first, in local time, without empty fields", () => {
    const content = [
      { timestamp: at(1), level: "info", category: "system", action: "app_update_check", result: "startup", message: null, error: null },
      { timestamp: at(2), level: "error", category: "rules", action: "rule_save", result: "failed", message: "targets=2", error: "denied" },
    ].map((record) => JSON.stringify(record)).join("\n");
    expect(readableLog(`${content}\n`)).toBe([
      "2026-12-27 09:05:02  ERROR  rules  rule_save  failed  message=targets=2  error=denied",
      "2026-12-27 09:05:01  INFO  system  app_update_check  startup",
    ].join("\n"));
  });

  it("keeps every measurement of a performance record", () => {
    const line = JSON.stringify({ timestamp: at(3), module: "skills", totalMs: 0, requestCounts: { list: 2 }, requests: [] });
    expect(readableLog(line)).toBe('2026-12-27 09:05:03  module=skills  totalMs=0  requestCounts={"list":2}');
  });

  it("leaves lines it cannot read as they are and drops a cut first line", () => {
    expect(readableLog('not json\n{"level":"info"}')).toBe('{"level":"info"}\nnot json');
    expect(readableLog(`tail"}\n{"level":"info"}\n`, true)).toBe('{"level":"info"}');
    expect(readableLog('{"level":"info"}\n', true)).toBe('{"level":"info"}');
    expect(readableLog("")).toBe("");
  });
});
