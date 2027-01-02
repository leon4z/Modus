// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  cancelAppUpdate: vi.fn(),
  checkAppUpdate: vi.fn(),
  getAppUpdateState: vi.fn(),
  installAppUpdate: vi.fn(),
  restartAppForUpdate: vi.fn(),
  skipAppUpdate: vi.fn(),
}));
vi.mock("$lib/features/appUpdates/api/appUpdates.js", () => api);

import UpdatePrompt from "$lib/features/appUpdates/components/UpdatePrompt.svelte";
import { appUpdateState, normalizeAppUpdateState, updateAndRestart } from "$lib/features/appUpdates/stores/appUpdateState.js";
import { holdUnsavedChanges, setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
import { applyLanguagePreference } from "$lib/shared/i18n/index.js";

const offer = (version = "0.2.0") => ({ candidateId: version, version, currentVersion: "0.1.0", channel: "stable" });
const state = (overrides = {}) => normalizeAppUpdateState({ status: "available", channel: "stable", canCheck: true, availableUpdate: offer(), ...overrides });
const button = (name) => screen.findByRole("button", { name });

describe("update prompt", () => {
  let release;
  beforeEach(() => {
    vi.resetAllMocks();
    applyLanguagePreference("en");
    release = null;
    appUpdateState.set(state());
    api.installAppUpdate.mockResolvedValue(state({ status: "restart_needed" }));
  });
  afterEach(() => { cleanup(); release?.(); setDiscardPrompt(null); });

  it("updates and restarts from one click", async () => {
    render(UpdatePrompt);
    await fireEvent.click(await button("Update and restart"));
    await waitFor(() => expect(api.restartAppForUpdate).toHaveBeenCalledTimes(1));
    expect(api.installAppUpdate.mock.calls[0][0]).toBe("0.2.0");
  });

  it("keeps an unsaved draft until the user agrees to drop it", async () => {
    release = holdUnsavedChanges();
    const ask = vi.fn().mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    setDiscardPrompt(ask);
    render(UpdatePrompt);
    await fireEvent.click(await button("Update and restart"));
    await fireEvent.click(await button("Restart"));
    expect(ask).toHaveBeenCalledTimes(1);
    expect(api.restartAppForUpdate).not.toHaveBeenCalled();
    await fireEvent.click(await button("Restart"));
    await waitFor(() => expect(api.restartAppForUpdate).toHaveBeenCalledTimes(1));
  });

  it("stays closed for the same version and returns for a newer one", async () => {
    render(UpdatePrompt);
    await fireEvent.click(await button("Later"));
    expect(screen.queryByRole("status")).toBeNull();
    appUpdateState.set(state({ status: "checking" }));
    appUpdateState.set(state());
    await Promise.resolve();
    expect(screen.queryByRole("status")).toBeNull();
    appUpdateState.set(state({ availableUpdate: offer("0.3.0") }));
    expect(await screen.findByText("Version 0.3.0 is available")).toBeInTheDocument();
  });

  it("does not offer a version found earlier when automatic checks are off", async () => {
    appUpdateState.set(state({ autoCheck: false }));
    render(UpdatePrompt);
    expect(screen.queryByRole("status")).toBeNull();
    appUpdateState.set(state({ autoCheck: false, status: "restart_needed" }));
    expect(await button("Restart")).toBeInTheDocument();
  });

  it("shows how far the download is and returns to the offer when it is cancelled", async () => {
    let finish;
    api.installAppUpdate.mockReturnValue(new Promise((resolve) => { finish = resolve; }));
    render(UpdatePrompt);
    await fireEvent.click(await button("Update and restart"));
    const bar = screen.getByRole("progressbar");
    expect(bar).not.toHaveAttribute("aria-valuenow");
    const [, attempt, , progress] = api.installAppUpdate.mock.calls[0];
    progress({ received: 3_200_000, total: 12_800_000 });
    expect(await screen.findByText("3.2 / 12.8 MB")).toBeInTheDocument();
    expect(bar).toHaveAttribute("aria-valuenow", "25");
    // Not every server says how much there is.
    progress({ received: 3_300_000, total: null });
    expect(await screen.findByText("3.3 MB")).toBeInTheDocument();

    await fireEvent.click(await button("Cancel"));
    expect(api.cancelAppUpdate.mock.calls).toEqual([[attempt]]);
    finish(state({ status: "cancelled" }));
    expect(await button("Update and restart")).toBeEnabled();
    expect(get(appUpdateState).status).toBe("available");
    expect(api.restartAppForUpdate).not.toHaveBeenCalled();
    // A failed check in the background stays quiet again.
    appUpdateState.set(state({ status: "failed", lastFailureSummary: "source" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());

    // Once the package is there, it is too late to cancel, and the next download starts from nothing.
    appUpdateState.set(state());
    api.installAppUpdate.mockReturnValue(new Promise(() => {}));
    await fireEvent.click(await button("Update and restart"));
    expect(screen.queryByText("3.2 / 12.8 MB")).toBeNull();
    expect(api.installAppUpdate.mock.lastCall[1]).toBeGreaterThan(attempt);
    api.installAppUpdate.mock.lastCall[2]();
    await waitFor(async () => expect(await button("Cancel")).toBeDisabled());
  });

  it("says when the download was too slow", async () => {
    api.installAppUpdate.mockResolvedValue(state({ status: "failed", lastFailureSummary: "slow" }));
    render(UpdatePrompt);
    // Started in Settings, which the user has left since.
    await updateAndRestart();
    expect(await screen.findByText(/too slow/)).toBeInTheDocument();
    api.checkAppUpdate.mockResolvedValue(state({ status: "failed", lastFailureSummary: "source" }));
    await fireEvent.click(await button("Try again"));
    expect(await screen.findByText(/Could not check for updates/)).toBeInTheDocument();
  });

  it("reports a failed update but not a failed background check", async () => {
    render(UpdatePrompt);
    appUpdateState.set(state({ status: "failed", lastFailureSummary: "source" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    appUpdateState.set(state());
    api.installAppUpdate.mockResolvedValue(state({ status: "failed", availableUpdate: null, lastFailureSummary: "download" }));
    await fireEvent.click(await button("Update and restart"));
    expect(await screen.findByText("Update not completed")).toBeInTheDocument();
    expect(api.restartAppForUpdate).not.toHaveBeenCalled();
    api.checkAppUpdate.mockResolvedValue(state());
    await fireEvent.click(await button("Try again"));
    expect(await button("Update and restart")).toBeEnabled();
    expect(get(appUpdateState).status).toBe("available");
  });
});
