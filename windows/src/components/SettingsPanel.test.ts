import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import SettingsPanel from "./SettingsPanel.svelte";
import type { AppState, StatusView } from "../lib/types";
import * as ipc from "../lib/ipc";

vi.mock("../lib/ipc", () => ({
  setSetting: vi.fn(() => Promise.resolve()),
  toggleComponent: vi.fn(() => Promise.resolve()),
  testNotification: vi.fn(() => Promise.resolve()),
  hideFlyout: vi.fn(() => Promise.resolve()),
}));

const setSetting = vi.mocked(ipc.setSetting);
const toggleComponent = vi.mocked(ipc.toggleComponent);
const testNotification = vi.mocked(ipc.testNotification);

function status(): StatusView {
  return {
    effectiveIndicator: "none",
    description: "All Systems Operational",
    incidents: [],
    affected: [],
    components: [
      { id: "c1", name: "claude.ai", status: "operational", tracked: true },
      { id: "c2", name: "Claude API (api.anthropic.com)", status: "operational", tracked: false },
    ],
    hasIssue: false,
    lastUpdated: null,
  };
}

function makeApp(over: { settings?: Partial<AppState["settings"]>; system?: Partial<AppState["system"]>; status?: StatusView | null } = {}): AppState {
  return {
    appVersion: "1.0.0",
    cookie: { present: true, masked: "sk-…abcd" },
    auth: "ok",
    usage: null,
    fetch: { loading: false, error: null, info: null, lastSuccess: null, stale: false, consecutiveFailures: 0 },
    status: over.status === undefined ? status() : over.status,
    banner: null,
    updateInstall: { canInstall: false, installing: false, progress: null, error: null },
    settings: {
      usageAlerts: true,
      statusAlerts: false,
      shortcutEnabled: true,
      shortcut: "Ctrl+Alt+U",
      paceMarker: false,
      resetTimeStyle: "countdown",
      appearance: "system",
      trackedComponentIds: null,
      alertThresholds: [25, 50, 75, 90],
      perLimitAlerts: false,
      feedUrl: "",
      ...over.settings,
    },
    system: {
      autostart: false,
      hotkeyRegistered: true,
      hotkeyError: null,
      dark: false,
      highContrast: false,
      win11: true,
      ...over.system,
    },
    ui: { showPinTip: false, openCookiePanel: false, focusSection: null, focusSeq: 0 },
    history: [],
    accounts: [],
  };
}

function renderOpen(app = makeApp()) {
  return render(SettingsPanel, { props: { app, open: true } });
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => cleanup());

describe("SettingsPanel toggle", () => {
  it("shows Settings / Hide Settings and expands the card", async () => {
    render(SettingsPanel, { props: { app: makeApp(), open: false } });
    const btn = screen.getByRole("button", { name: "Settings" });
    expect(btn).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Start with Windows")).toBeNull();
    await fireEvent.click(btn);
    expect(screen.getByRole("button", { name: "Hide Settings" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Start with Windows")).toBeInTheDocument();
  });
});

describe("SettingsPanel checkboxes", () => {
  it("autostart reflects system.autostart and sends startWithWindows", async () => {
    const { unmount } = renderOpen(makeApp({ system: { autostart: true } }));
    const box = screen.getByRole("checkbox", { name: "Start with Windows" });
    expect(box).toBeChecked();
    await fireEvent.click(box);
    expect(setSetting).toHaveBeenCalledWith({ startWithWindows: false });
    // Controlled: stays as the real OS state until Rust pushes a new one.
    expect(box).toBeChecked();
    unmount();

    renderOpen(makeApp({ system: { autostart: false } }));
    const off = screen.getByRole("checkbox", { name: "Start with Windows" });
    expect(off).not.toBeChecked();
    await fireEvent.click(off);
    expect(setSetting).toHaveBeenLastCalledWith({ startWithWindows: true });
  });

  it("reflects new state pushed by Rust", async () => {
    const { rerender } = renderOpen(makeApp({ system: { autostart: false } }));
    const box = screen.getByRole("checkbox", { name: "Start with Windows" });
    await fireEvent.click(box);
    await rerender({ app: makeApp({ system: { autostart: true } }), open: true });
    expect(box).toBeChecked();
  });

  it.each([
    ["checkbox", "Enable usage notifications", { usageAlerts: false }],
    ["checkbox", "Enable status notifications", { statusAlerts: true }],
    ["checkbox", "Also alert for weekly Sonnet, weekly Fable and extra usage", { perLimitAlerts: true }],
    ["switch", "Keyboard shortcut", { shortcutEnabled: false }],
    ["checkbox", "Show pace marker", { paceMarker: true }],
  ] as const)("%s %s sends %o", async (role, name, patch) => {
    renderOpen();
    await fireEvent.click(screen.getByRole(role, { name }));
    expect(setSetting).toHaveBeenCalledWith(patch);
  });

  it("captions name the thresholds and the shortcut copy", () => {
    renderOpen();
    expect(screen.getByText("Get alerts at 25%, 50%, 75% and 90% of your usage limit")).toBeInTheDocument();
    expect(screen.getByText("Launch automatically when you sign in to Windows")).toBeInTheDocument();
    expect(screen.getByText("Toggle the flyout from anywhere. Turn off if it clashes with another app.")).toBeInTheDocument();
  });

  it("Test Notification calls ipc.testNotification", async () => {
    renderOpen();
    await fireEvent.click(screen.getByRole("button", { name: "Test Notification" }));
    expect(testNotification).toHaveBeenCalledTimes(1);
  });
});

describe("SettingsPanel pills", () => {
  it("reset times pills send resetTimeStyle", async () => {
    renderOpen();
    const group = screen.getByRole("radiogroup", { name: "Reset times" });
    const timeLeft = within(group).getByRole("radio", { name: "Time left" });
    expect(timeLeft).toHaveAttribute("aria-checked", "true");
    await fireEvent.click(within(group).getByRole("radio", { name: "Date" }));
    expect(setSetting).toHaveBeenCalledWith({ resetTimeStyle: "date" });
  });

  it("appearance pills send appearance and support arrow keys", async () => {
    renderOpen();
    const group = screen.getByRole("radiogroup", { name: "Appearance" });
    await fireEvent.click(within(group).getByRole("radio", { name: "Light" }));
    expect(setSetting).toHaveBeenCalledWith({ appearance: "light" });

    const system = within(group).getByRole("radio", { name: "System" });
    expect(system).toHaveAttribute("tabindex", "0");
    expect(within(group).getByRole("radio", { name: "Dark" })).toHaveAttribute("tabindex", "-1");
    await fireEvent.keyDown(system, { key: "ArrowRight" });
    expect(setSetting).toHaveBeenLastCalledWith({ appearance: "dark" });
    await fireEvent.keyDown(system, { key: "ArrowLeft" });
    expect(setSetting).toHaveBeenLastCalledWith({ appearance: "light" });
  });

  it("does not resend the selected value", async () => {
    renderOpen();
    await fireEvent.click(screen.getByRole("radio", { name: "System" }));
    expect(setSetting).not.toHaveBeenCalled();
  });
});

describe("SettingsPanel shortcut capture", () => {
  it("shows the current combo as keycaps", () => {
    const { container } = renderOpen();
    expect([...container.querySelectorAll("kbd")].map((k) => k.textContent)).toEqual(["Ctrl", "Alt", "U"]);
  });

  it("records a combo and sends it", async () => {
    renderOpen();
    await fireEvent.click(screen.getByRole("button", { name: "Change" }));
    expect(screen.getByText(/Press the new shortcut/)).toBeInTheDocument();
    // Modifier-only press keeps listening.
    await fireEvent.keyDown(window, { key: "Control", code: "ControlLeft", ctrlKey: true });
    expect(setSetting).not.toHaveBeenCalled();
    await fireEvent.keyDown(window, { key: "K", code: "KeyK", ctrlKey: true, shiftKey: true });
    expect(setSetting).toHaveBeenCalledWith({ shortcut: "Ctrl+Shift+K" });
    expect(screen.queryByText(/Press the new shortcut/)).toBeNull();
  });

  it("refuses combos without Ctrl, Alt or Win and keeps capturing", async () => {
    renderOpen();
    await fireEvent.click(screen.getByRole("button", { name: "Change" }));
    await fireEvent.keyDown(window, { key: "K", code: "KeyK", shiftKey: true });
    expect(setSetting).not.toHaveBeenCalled();
    expect(screen.getByText("Use at least Ctrl, Alt or Win with a key.")).toBeInTheDocument();
    expect(screen.getByText(/Press the new shortcut/)).toBeInTheDocument();
  });

  it("Esc cancels capture without reaching App's Esc-to-close", async () => {
    const appEsc = vi.fn();
    window.addEventListener("keydown", appEsc); // stands in for App's listener
    try {
      renderOpen();
      await fireEvent.click(screen.getByRole("button", { name: "Change" }));
      const target = screen.getByText(/Press the new shortcut/);
      await fireEvent.keyDown(target, { key: "Escape", code: "Escape" });
      expect(appEsc).not.toHaveBeenCalled();
      expect(setSetting).not.toHaveBeenCalled();
      expect(screen.queryByText(/Press the new shortcut/)).toBeNull();
      expect(screen.getByRole("button", { name: "Change" })).toBeInTheDocument();
      // Panel stays open.
      expect(screen.getByRole("button", { name: "Hide Settings" })).toBeInTheDocument();

      // Outside capture, Esc reaches App again.
      await fireEvent.keyDown(document.body, { key: "Escape", code: "Escape" });
      expect(appEsc).toHaveBeenCalledTimes(1);
    } finally {
      window.removeEventListener("keydown", appEsc);
    }
  });

  it("shows system.hotkeyError", () => {
    renderOpen(makeApp({ system: { hotkeyError: "Ctrl+Alt+U is already used by another app. Pick another shortcut." } }));
    const err = screen.getByText("Ctrl+Alt+U is already used by another app. Pick another shortcut.");
    expect(err).toHaveClass("error");
  });
});

describe("SettingsPanel thresholds", () => {
  it("removes a threshold", async () => {
    renderOpen();
    await fireEvent.click(screen.getByRole("button", { name: "Remove 50%" }));
    expect(setSetting).toHaveBeenCalledWith({ alertThresholds: [25, 75, 90] });
  });

  it("adds a threshold in sorted order", async () => {
    renderOpen();
    const input = screen.getByRole("spinbutton", { name: /New alert level/ });
    await fireEvent.input(input, { target: { value: "60" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(setSetting).toHaveBeenCalledWith({ alertThresholds: [25, 50, 60, 75, 90] });
  });

  it("adds on Enter", async () => {
    renderOpen(makeApp({ settings: { alertThresholds: [80] } }));
    const input = screen.getByRole("spinbutton", { name: /New alert level/ });
    await fireEvent.input(input, { target: { value: "95" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(setSetting).toHaveBeenCalledWith({ alertThresholds: [80, 95] });
  });

  it("rejects out-of-range values and ignores duplicates", async () => {
    renderOpen();
    const input = screen.getByRole("spinbutton", { name: /New alert level/ });
    await fireEvent.input(input, { target: { value: "150" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(setSetting).not.toHaveBeenCalled();
    expect(screen.getByText("Enter a whole number from 1 to 100.")).toBeInTheDocument();

    await fireEvent.input(input, { target: { value: "50" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(setSetting).not.toHaveBeenCalled();
  });

  it("keeps at least one threshold", () => {
    renderOpen(makeApp({ settings: { alertThresholds: [90] } }));
    expect(screen.getByRole("button", { name: "Remove 90%" })).toBeDisabled();
    expect(screen.getByText("Get alerts at 90% of your usage limit")).toBeInTheDocument();
  });
});

describe("SettingsPanel tracked services", () => {
  it("lists components with tracked state and toggles by id", async () => {
    renderOpen();
    const tracked = screen.getByRole("checkbox", { name: "claude.ai" });
    const untracked = screen.getByRole("checkbox", { name: "Claude API (api.anthropic.com)" });
    expect(tracked).toBeChecked();
    expect(untracked).not.toBeChecked();
    await fireEvent.click(untracked);
    expect(toggleComponent).toHaveBeenCalledWith("c2");
  });

  it("shows a placeholder before the first status check", () => {
    renderOpen(makeApp({ status: null }));
    expect(screen.getByText("Services appear after the first status check.")).toBeInTheDocument();
  });
});
