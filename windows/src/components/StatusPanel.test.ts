import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import StatusPanel from "./StatusPanel.svelte";
import * as ipc from "../lib/ipc";
import type { StatusView } from "../lib/types";

vi.mock("../lib/ipc", () => ({
  openUrl: vi.fn(() => Promise.resolve()),
}));

vi.stubEnv("TZ", "UTC");

const NOW = new Date("2026-01-31T12:00:00Z");
const MIN = 60_000;
const ago = (ms: number) => new Date(NOW.getTime() - ms).toISOString();

function view(over: Partial<StatusView> = {}): StatusView {
  return {
    effectiveIndicator: "none",
    description: "All Systems Operational",
    incidents: [],
    affected: [],
    components: [
      { id: "c1", name: "claude.ai", status: "operational", tracked: true },
      { id: "c2", name: "Claude API (api.anthropic.com)", status: "operational", tracked: true },
      { id: "c3", name: "Claude Code", status: "operational", tracked: false },
    ],
    hasIssue: false,
    lastUpdated: ago(5 * MIN),
    ...over,
  };
}

beforeEach(() => vi.clearAllMocks());
// No vitest globals, so testing-library cannot auto-unmount between tests.
afterEach(() => cleanup());

describe("StatusPanel", () => {
  it("operational: green dot, headline, context, no Details button", () => {
    const { container } = render(StatusPanel, { props: { status: view(), now: NOW, detailsOpen: false } });
    expect(screen.getByText("All Claude services operational")).toBeInTheDocument();
    expect(screen.getByText("Tracks claude.ai, Claude API · checked 5 mins ago")).toBeInTheDocument();
    expect(container.querySelector(".dot")?.getAttribute("data-color")).toBe("green");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("incident: Details toggle expands and collapses the incident panel", async () => {
    const status = view({
      effectiveIndicator: "major",
      description: "Partial System Outage",
      hasIssue: true,
      incidents: [{
        id: "i1",
        name: "Elevated errors on Claude API",
        status: "investigating",
        latestUpdate: "We are investigating elevated error rates.",
        updatedAt: ago(10 * MIN),
        componentIds: ["c2"],
      }],
      affected: [{ id: "c2", name: "Claude API (api.anthropic.com)", status: "partial_outage" }],
    });
    const { container } = render(StatusPanel, { props: { status, now: NOW, detailsOpen: false } });
    expect(screen.getByText("Partial System Outage")).toBeInTheDocument();
    expect(screen.getByText("Affects: Claude API")).toBeInTheDocument();
    expect(container.querySelector(".dot")?.getAttribute("data-color")).toBe("orange");

    const toggle = screen.getByRole("button", { name: /Details/ });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Elevated errors on Claude API")).toBeNull();

    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(toggle).toHaveTextContent("Hide ▴");
    expect(screen.getByText("Elevated errors on Claude API")).toBeInTheDocument();
    const badge = screen.getByText("INVESTIGATING");
    expect(badge.getAttribute("data-color")).toBe("red");
    expect(screen.getByText("Updated 10 mins ago")).toBeInTheDocument();
    expect(screen.getByText("We are investigating elevated error rates.")).toBeInTheDocument();
    expect(screen.getByText("Checked 5 mins ago")).toBeInTheDocument();
    // Incidents present: no affected-services fallback list.
    expect(screen.queryByText("Affected services")).toBeNull();

    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Elevated errors on Claude API")).toBeNull();
  });

  it("affected-only: lists short names with component labels", () => {
    const status = view({
      effectiveIndicator: "minor",
      description: "Degraded Performance",
      hasIssue: true,
      affected: [
        { id: "c2", name: "Claude API (api.anthropic.com)", status: "degraded_performance" },
        { id: "c1", name: "claude.ai", status: "under_maintenance" },
      ],
    });
    const { container } = render(StatusPanel, { props: { status, now: NOW, detailsOpen: true } });
    expect(container.querySelector(".dot")?.getAttribute("data-color")).toBe("yellow");
    expect(screen.getByText("Affected services")).toBeInTheDocument();
    const items = screen.getAllByRole("listitem");
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveTextContent("Claude API");
    expect(items[0]).not.toHaveTextContent("api.anthropic.com");
    expect(items[0]).toHaveTextContent("degraded");
    expect(items[1]).toHaveTextContent("claude.ai");
    expect(items[1]).toHaveTextContent("maintenance");
  });

  it("detailsOpen without an issue shows nothing extra", () => {
    render(StatusPanel, { props: { status: view(), now: NOW, detailsOpen: true } });
    expect(screen.queryByText("Open status page →")).toBeNull();
  });

  it("Open status page opens status.claude.com", async () => {
    const status = view({
      effectiveIndicator: "critical",
      description: "Major Outage",
      hasIssue: true,
      affected: [{ id: "c1", name: "claude.ai", status: "major_outage" }],
    });
    render(StatusPanel, { props: { status, now: NOW, detailsOpen: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Open status page →" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://status.claude.com");
  });
});
