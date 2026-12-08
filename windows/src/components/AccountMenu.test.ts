import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, cleanup, screen, fireEvent } from "@testing-library/svelte";
import type { AccountView } from "../lib/types";

vi.mock("../lib/ipc", () => ({
  addAccount: vi.fn(() => Promise.resolve()),
  switchAccount: vi.fn(() => Promise.resolve()),
  removeAccount: vi.fn(() => Promise.resolve()),
  renameAccount: vi.fn(() => Promise.resolve()),
}));

import * as ipc from "../lib/ipc";
import AccountMenu from "./AccountMenu.svelte";

const accounts: AccountView[] = [
  { id: "a1", label: "Work", active: true },
  { id: "a2", label: "Personal", active: false },
];

async function openMenu() {
  await fireEvent.click(screen.getByRole("button", { name: "Account: Work" }));
  return screen.getByRole("menu");
}

beforeEach(() => vi.clearAllMocks());
afterEach(() => cleanup());

describe("AccountMenu", () => {
  it("renders nothing with no accounts", () => {
    const { container } = render(AccountMenu, { accounts: [] });
    expect(container.querySelector("button")).toBeNull();
  });

  it("shows the active account and opens a menu", async () => {
    render(AccountMenu, { accounts });
    const trigger = screen.getByRole("button", { name: "Account: Work" });
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    await openMenu();
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    const radios = screen.getAllByRole("menuitemradio");
    expect(radios.map((r) => r.textContent?.replace(/[✓\s]+/g, " ").trim())).toEqual(["Work", "Personal"]);
    expect(radios[0]).toHaveAttribute("aria-checked", "true");
    expect(document.activeElement).toBe(radios[0]);
  });

  it("switches account on click and closes", async () => {
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.click(screen.getByRole("menuitemradio", { name: /Personal/ }));
    expect(ipc.switchAccount).toHaveBeenCalledWith("a2");
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("clicking the active account does not switch", async () => {
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.click(screen.getByRole("menuitemradio", { name: /Work/ }));
    expect(ipc.switchAccount).not.toHaveBeenCalled();
  });

  it("renames inline with Enter", async () => {
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.click(screen.getByRole("menuitem", { name: "Rename Personal" }));
    const input = screen.getByRole("textbox", { name: "New name for Personal" }) as HTMLInputElement;
    expect(input.value).toBe("Personal");
    await fireEvent.input(input, { target: { value: "  Home  " } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(ipc.renameAccount).toHaveBeenCalledWith("a2", "Home");
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("Esc cancels a rename without closing the menu or reaching the window", async () => {
    const windowEsc = vi.fn();
    window.addEventListener("keydown", windowEsc);
    try {
      render(AccountMenu, { accounts });
      await openMenu();
      await fireEvent.click(screen.getByRole("menuitem", { name: "Rename Work" }));
      const input = screen.getByRole("textbox");
      await fireEvent.input(input, { target: { value: "Changed" } });
      await fireEvent.keyDown(input, { key: "Escape" });
      expect(ipc.renameAccount).not.toHaveBeenCalled();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.getByRole("menu")).toBeInTheDocument();
      expect(windowEsc).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener("keydown", windowEsc);
    }
  });

  it("remove asks for inline confirmation", async () => {
    const confirmSpy = vi.spyOn(window, "confirm");
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.click(screen.getByRole("menuitem", { name: "Remove Personal" }));
    expect(screen.getByText("Remove Personal?")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("menuitem", { name: "No" }));
    expect(ipc.removeAccount).not.toHaveBeenCalled();
    expect(screen.queryByText("Remove Personal?")).toBeNull();

    await fireEvent.click(screen.getByRole("menuitem", { name: "Remove Personal" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Yes" }));
    expect(ipc.removeAccount).toHaveBeenCalledWith("a2");
    expect(confirmSpy).not.toHaveBeenCalled();
    confirmSpy.mockRestore();
  });

  it("Add account calls ipc and closes", async () => {
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.click(screen.getByRole("menuitem", { name: /Add account/ }));
    expect(ipc.addAccount).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("Esc closes the menu, refocuses the trigger and does not reach the window", async () => {
    const windowEsc = vi.fn();
    window.addEventListener("keydown", windowEsc);
    try {
      render(AccountMenu, { accounts });
      const menu = await openMenu();
      await fireEvent.keyDown(menu, { key: "Escape" });
      expect(screen.queryByRole("menu")).toBeNull();
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Account: Work" }));
      expect(windowEsc).not.toHaveBeenCalled();
      // Closed: Esc reaches the window again (App hides the flyout).
      await fireEvent.keyDown(document.body, { key: "Escape" });
      expect(windowEsc).toHaveBeenCalledOnce();
    } finally {
      window.removeEventListener("keydown", windowEsc);
    }
  });

  it("closes on outside click", async () => {
    render(AccountMenu, { accounts });
    await openMenu();
    await fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("arrow keys move focus between items", async () => {
    render(AccountMenu, { accounts });
    const menu = await openMenu();
    const items = Array.from(menu.querySelectorAll<HTMLElement>('[role^="menuitem"]'));
    expect(document.activeElement).toBe(items[0]);
    await fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(document.activeElement).toBe(items[1]);
    await fireEvent.keyDown(menu, { key: "ArrowUp" });
    await fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(document.activeElement).toBe(items[items.length - 1]);
  });
});
