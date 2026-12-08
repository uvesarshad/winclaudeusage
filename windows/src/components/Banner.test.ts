import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Banner from "./Banner.svelte";
import * as ipc from "../lib/ipc";
import type { BannerView, UpdateInstallView } from "../lib/types";

vi.mock("../lib/ipc", () => ({
  openUrl: vi.fn(() => Promise.resolve()),
  dismissBanner: vi.fn(() => Promise.resolve()),
  installUpdate: vi.fn(() => Promise.resolve()),
}));

vi.stubEnv("TZ", "UTC");

const idle: UpdateInstallView = { canInstall: false, installing: false, progress: null, error: null };

const message: BannerView = {
  kind: "message",
  id: "m1",
  heading: "Heads up",
  title: "New feature",
  body: "Something changed.",
  buttons: [
    { label: "Learn more", url: "https://example.com/more", action: null, style: "primary" },
    { label: "Got it", url: null, action: "dismiss", style: null },
  ],
};

const update: BannerView = {
  kind: "update",
  version: "2.1.0",
  title: "Faster refresh",
  body: "Bug fixes and improvements.",
  buttons: [{ label: "Release notes", url: "https://example.com/notes", action: null, style: null }],
};

beforeEach(() => vi.clearAllMocks());
// No vitest globals, so testing-library cannot auto-unmount between tests.
afterEach(() => cleanup());

describe("Banner: message", () => {
  it("renders heading, title, body and styled buttons", () => {
    render(Banner, { props: { banner: message, install: idle } });
    expect(screen.getByText("Heads up")).toBeInTheDocument();
    expect(screen.getByText("New feature")).toBeInTheDocument();
    expect(screen.getByText("Something changed.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Learn more" })).toHaveClass("btn", "primary");
    const gotIt = screen.getByRole("button", { name: "Got it" });
    expect(gotIt).toHaveClass("btn");
    expect(gotIt).not.toHaveClass("primary");
    expect(screen.queryByRole("button", { name: "Install update" })).toBeNull();
  });

  it("omits empty heading, title and body", () => {
    const bare: BannerView = { ...message, heading: null, title: "", body: "", buttons: [] };
    const { container } = render(Banner, { props: { banner: bare, install: idle } });
    expect(container.querySelector(".strong")).toBeNull();
    expect(container.querySelector(".title")).toBeNull();
    expect(container.querySelector(".body")).toBeNull();
    expect(container.querySelector(".buttons")).toBeNull();
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeInTheDocument();
  });

  it("close button dismisses", async () => {
    render(Banner, { props: { banner: message, install: idle } });
    await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(ipc.dismissBanner).toHaveBeenCalledTimes(1);
  });

  it("url button opens the url; dismiss action dismisses", async () => {
    render(Banner, { props: { banner: message, install: idle } });
    await fireEvent.click(screen.getByRole("button", { name: "Learn more" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://example.com/more");
    expect(ipc.dismissBanner).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Got it" }));
    expect(ipc.dismissBanner).toHaveBeenCalledTimes(1);
    expect(ipc.openUrl).toHaveBeenCalledTimes(1);
  });

  it("install action calls installUpdate (and url + action both fire)", async () => {
    const b: BannerView = {
      ...message,
      buttons: [{ label: "Update", url: "https://example.com/u", action: "install", style: "primary" }],
    };
    render(Banner, { props: { banner: b, install: idle } });
    await fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(ipc.installUpdate).toHaveBeenCalledTimes(1);
    expect(ipc.openUrl).toHaveBeenCalledWith("https://example.com/u");
  });
});

describe("Banner: update", () => {
  it("renders version line, title, body, feed buttons; no Install without canInstall", () => {
    render(Banner, { props: { banner: update, install: idle } });
    expect(screen.getByText(/Version 2\.1\.0 available/)).toBeInTheDocument();
    expect(screen.getByText("Faster refresh")).toBeInTheDocument();
    expect(screen.getByText("Bug fixes and improvements.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Release notes" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Install update" })).toBeNull();
  });

  it("shows a leading primary Install update button when installable", async () => {
    const { container } = render(Banner, { props: { banner: update, install: { ...idle, canInstall: true } } });
    const buttons = container.querySelectorAll(".buttons button");
    expect(buttons[0]).toHaveTextContent("Install update");
    expect(buttons[0]).toHaveClass("btn", "primary");
    expect(buttons[1]).toHaveTextContent("Release notes");
    await fireEvent.click(screen.getByRole("button", { name: "Install update" }));
    expect(ipc.installUpdate).toHaveBeenCalledTimes(1);
  });

  it("message banners never show Install update", () => {
    render(Banner, { props: { banner: message, install: { ...idle, canInstall: true } } });
    expect(screen.queryByRole("button", { name: "Install update" })).toBeNull();
  });

  it("installing with progress shows percent, a determinate bar and disables buttons", () => {
    render(Banner, {
      props: { banner: update, install: { canInstall: true, installing: true, progress: 0.42, error: null } },
    });
    expect(screen.getByText("Installing… 42%")).toBeInTheDocument();
    const bar = screen.getByRole("progressbar");
    expect(bar).toHaveAttribute("aria-valuenow", "42");
    expect((bar.querySelector(".fill") as HTMLElement).style.width).toBe("42%");
    expect(screen.getByRole("button", { name: "Install update" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Release notes" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeDisabled();
  });

  it("installing without progress shows an indeterminate bar", () => {
    render(Banner, {
      props: { banner: update, install: { canInstall: true, installing: true, progress: null, error: null } },
    });
    expect(screen.getByText("Installing…")).toBeInTheDocument();
    const bar = screen.getByRole("progressbar");
    expect(bar).not.toHaveAttribute("aria-valuenow");
    expect(bar.querySelector(".fill.indeterminate")).not.toBeNull();
  });

  it("shows the install error", () => {
    render(Banner, {
      props: { banner: update, install: { canInstall: true, installing: false, progress: null, error: "Download failed" } },
    });
    const err = screen.getByRole("alert");
    expect(err).toHaveTextContent("Download failed");
    expect(err).toHaveClass("error");
    expect(screen.getByRole("button", { name: "Install update" })).toBeEnabled();
    expect(screen.queryByRole("progressbar")).toBeNull();
  });
});
