import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, cleanup, screen, fireEvent, waitFor } from "@testing-library/svelte";
import type { AppState } from "../lib/types";

vi.mock("../lib/ipc", () => ({
  saveCookie: vi.fn(() => Promise.resolve()),
  clearCookie: vi.fn(() => Promise.resolve()),
  startSignIn: vi.fn(() => Promise.resolve()),
  openUrl: vi.fn(() => Promise.resolve()),
}));

import * as ipc from "../lib/ipc";
import CookiePanel from "./CookiePanel.svelte";

type Overrides = { cookie?: Partial<AppState["cookie"]>; fetch?: Partial<AppState["fetch"]>; auth?: AppState["auth"] };

function makeApp(o: Overrides = {}): AppState {
  return {
    appVersion: "1.0.0",
    cookie: { present: false, masked: null, ...o.cookie },
    auth: o.auth ?? "noCookie",
    usage: null,
    fetch: { loading: false, error: null, info: null, lastSuccess: null, stale: false, consecutiveFailures: 0, ...o.fetch },
    status: null,
    banner: null,
    updateInstall: { canInstall: false, installing: false, progress: null, error: null },
    settings: {
      usageAlerts: true, statusAlerts: true, shortcutEnabled: false, shortcut: "", paceMarker: true,
      resetTimeStyle: "countdown", appearance: "system", trackedComponentIds: null,
      alertThresholds: [75, 90], perLimitAlerts: false, feedUrl: "",
    },
    system: { autostart: false, hotkeyRegistered: false, hotkeyError: null, dark: false, highContrast: false, win11: true },
    ui: { showPinTip: false, openCookiePanel: false, focusSection: null, focusSeq: 0 },
    history: [],
    accounts: [],
  };
}

const textarea = () => screen.getByLabelText("Paste full cookie string:") as HTMLTextAreaElement;

beforeEach(() => vi.clearAllMocks());
afterEach(() => cleanup());

describe("CookiePanel", () => {
  it("toggle label reflects open state and whether a cookie is saved", async () => {
    const { rerender } = render(CookiePanel, { app: makeApp(), open: false });
    const toggle = screen.getByRole("button", { name: "Set Session Cookie" });
    expect(screen.queryByText("How to get your session cookie:")).toBeNull();
    await fireEvent.click(toggle);
    expect(screen.getByRole("button", { name: "Hide Cookie" })).toHaveAttribute("aria-expanded", "true");
    await rerender({ app: makeApp({ cookie: { present: true, masked: "anth…abcd" } }), open: false });
    expect(screen.getByRole("button", { name: "Update Session Cookie" })).toBeInTheDocument();
  });

  it("shows the Windows steps and tutorial links", async () => {
    render(CookiePanel, { app: makeApp(), open: true });
    expect(screen.getByText("How to get your session cookie:")).toBeInTheDocument();
    const stepTexts = screen.getAllByRole("listitem").map((li) => li.textContent?.trim());
    expect(stepTexts).toEqual([
      "1. Open Settings > Usage on claude.ai",
      "2. Press F12 (or Ctrl+Shift+I)",
      "3. Go to the Network tab",
      "4. Refresh the page, click the 'usage' request",
      "5. Find 'Cookie' under Request Headers",
      "6. Copy the full cookie value (starts with anthropic-device-id=...)",
    ]);
    await fireEvent.click(screen.getByRole("button", { name: "claude.ai" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://claude.ai/settings/usage");
    await fireEvent.click(screen.getByRole("button", { name: "View tutorial →" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://github.com/Artzainnn/ClaudeUsageBar/blob/main/setup-guide.png");
  });

  it("textarea has spellcheck and autocomplete off", () => {
    render(CookiePanel, { app: makeApp(), open: true });
    expect(textarea()).toHaveAttribute("spellcheck", "false");
    expect(textarea()).toHaveAttribute("autocomplete", "off");
    expect(textarea()).toHaveAttribute("placeholder", "Paste cookie here...");
  });

  it("shows the masked saved cookie only as a placeholder", () => {
    render(CookiePanel, { app: makeApp({ cookie: { present: true, masked: "anthropic-…wxyz" } }), open: true });
    expect(textarea()).toHaveAttribute("placeholder", "Saved: anthropic-…wxyz");
    expect(textarea().value).toBe("");
  });

  it("Save & Fetch sends the pasted text and clears the field", async () => {
    render(CookiePanel, { app: makeApp(), open: true });
    await fireEvent.input(textarea(), { target: { value: "anthropic-device-id=abc; sessionKey=xyz" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save & Fetch" }));
    expect(ipc.saveCookie).toHaveBeenCalledWith("anthropic-device-id=abc; sessionKey=xyz");
    await waitFor(() => expect(textarea().value).toBe(""));
  });

  it("Ctrl+Enter in the textarea saves", async () => {
    render(CookiePanel, { app: makeApp(), open: true });
    await fireEvent.input(textarea(), { target: { value: "sessionKey=1" } });
    await fireEvent.keyDown(textarea(), { key: "Enter", ctrlKey: true });
    expect(ipc.saveCookie).toHaveBeenCalledWith("sessionKey=1");
  });

  it("does not call ipc for an empty field and says why", async () => {
    render(CookiePanel, { app: makeApp(), open: true });
    await fireEvent.click(screen.getByRole("button", { name: "Save & Fetch" }));
    expect(ipc.saveCookie).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent("Cookie field is empty!");
  });

  it("Clear only appears when a cookie is saved", async () => {
    const { rerender } = render(CookiePanel, { app: makeApp(), open: true });
    expect(screen.queryByRole("button", { name: "Clear" })).toBeNull();
    await rerender({ app: makeApp({ cookie: { present: true, masked: "x…y" } }), open: true });
    await fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(ipc.clearCookie).toHaveBeenCalledOnce();
  });

  it("shows the expiry message when auth is expired", () => {
    render(CookiePanel, { app: makeApp({ auth: "expired", cookie: { present: true, masked: "a…b" } }), open: true });
    expect(screen.getByText("Your cookie has expired. Paste a fresh one to resume updates.")).toBeInTheDocument();
  });

  it("no expiry message when auth is ok", () => {
    render(CookiePanel, { app: makeApp({ auth: "ok" }), open: true });
    expect(screen.queryByText(/has expired/)).toBeNull();
  });

  it("shows fetch info and error lines", async () => {
    const { rerender } = render(CookiePanel, { app: makeApp({ fetch: { info: "Cookie saved, fetching..." } }), open: true });
    expect(screen.getByRole("status")).toHaveTextContent("Cookie saved, fetching...");
    await rerender({ app: makeApp({ fetch: { error: "Session expired (401)" } }), open: true });
    const err = screen.getByRole("alert");
    expect(err).toHaveTextContent("Session expired (401)");
    expect(err).toHaveClass("error");
  });

  it("sign-in link starts the embedded sign-in", async () => {
    render(CookiePanel, { app: makeApp(), open: true });
    await fireEvent.click(screen.getByRole("button", { name: "Or sign in to claude.ai in a window →" }));
    expect(ipc.startSignIn).toHaveBeenCalledOnce();
    expect(screen.getByText(/Google sign-in may be blocked/)).toBeInTheDocument();
  });

  it("has no donate link", () => {
    const { container } = render(CookiePanel, { app: makeApp(), open: true });
    expect(container.textContent?.toLowerCase()).not.toMatch(/coffee|donate/);
  });
});
