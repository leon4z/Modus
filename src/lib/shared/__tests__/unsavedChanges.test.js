import { get } from "svelte/store";
import { afterEach, expect, it, vi } from "vitest";
import { confirmDiscard, hasUnsavedChanges, holdUnsavedChanges, setDiscardPrompt } from "$lib/shared/unsavedChanges.js";

afterEach(() => setDiscardPrompt(null));

it("asks only while a draft is held, and follows the answer", async () => {
  const ask = vi.fn().mockResolvedValue(false);
  setDiscardPrompt(ask);
  expect(await confirmDiscard()).toBe(true);
  expect(ask).not.toHaveBeenCalled();

  const first = holdUnsavedChanges();
  const second = holdUnsavedChanges();
  expect(await confirmDiscard()).toBe(false);
  ask.mockResolvedValue(true);
  expect(await confirmDiscard()).toBe(true);

  first();
  first();
  expect(get(hasUnsavedChanges)).toBe(true);
  second();
  expect(get(hasUnsavedChanges)).toBe(false);
});

it("asks about one draft without the others, and never stacks two dialogs", async () => {
  const release = holdUnsavedChanges();
  let answer = /** @type {(value: boolean) => void} */ (() => {});
  const ask = vi.fn(() => /** @type {Promise<boolean>} */ (new Promise((resolve) => { answer = resolve; })));
  setDiscardPrompt(ask);
  expect(await confirmDiscard(false)).toBe(true);

  const waiting = confirmDiscard();
  expect(await confirmDiscard()).toBe(false);
  expect(ask).toHaveBeenCalledTimes(1);
  answer(true);
  expect(await waiting).toBe(true);
  release();
});
