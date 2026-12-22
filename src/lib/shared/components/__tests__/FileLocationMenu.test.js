// @ts-nocheck
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ revealInFinder: vi.fn(), openInTextEditor: vi.fn() }));
vi.mock("$lib/shared/api/openFile.js", () => api);

import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
import { locale } from "$lib/shared/i18n/index.js";

describe("FileLocationMenu", () => {
  beforeEach(() => {
    locale.set("en");
    api.revealInFinder.mockReset().mockResolvedValue(undefined);
    api.openInTextEditor.mockReset().mockResolvedValue(undefined);
  });
  afterEach(cleanup);

  it("acts on the file on screen and closes", async () => {
    const user = userEvent.setup();
    render(FileLocationMenu, { path: "/tmp/AGENTS.md" });
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Show in Finder" }));
    expect(api.revealInFinder).toHaveBeenCalledWith("/tmp/AGENTS.md");
    expect(screen.queryByRole("menu")).toBeNull();

    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Open in text editor" }));
    expect(api.openInTextEditor).toHaveBeenCalledWith("/tmp/AGENTS.md");
  });

  it("keeps the menu open to explain a failure", async () => {
    const user = userEvent.setup();
    api.openInTextEditor.mockRejectedValue("file_unavailable");
    render(FileLocationMenu, { path: "/tmp/gone.md" });
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Open in text editor" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open a text editor");
  });

  it("consumes Escape so a dialog behind it stays open", async () => {
    const user = userEvent.setup();
    const behind = vi.fn();
    window.addEventListener("keydown", behind);
    render(FileLocationMenu, { path: "/tmp/AGENTS.md" });
    await user.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    window.removeEventListener("keydown", behind);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(behind).not.toHaveBeenCalled();
  });
});
