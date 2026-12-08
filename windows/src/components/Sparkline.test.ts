import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import type { HistoryPoint } from "../lib/types";
import Sparkline from "./Sparkline.svelte";

vi.stubEnv("TZ", "UTC");

const NOW = new Date("2026-01-31T07:00:00Z").getTime();
const HOUR = 3_600_000;
const pt = (hoursAgo: number, session: number | null, weekly: number): HistoryPoint => ({
  at: new Date(NOW - hoursAgo * HOUR).toISOString(), session, weekly,
});

afterEach(cleanup);

describe("Sparkline", () => {
  it("renders nothing with fewer than two points", () => {
    const { container } = render(Sparkline, { history: [pt(1, 10, 10)] });
    expect(container.querySelector("svg")).toBeNull();
  });

  it("draws session usage with a min/max summary", () => {
    render(Sparkline, { history: [pt(72, 5, 10), pt(48, 62, 12), pt(1, 40, 15)] });
    const img = screen.getByRole("img");
    expect(img.getAttribute("aria-label")).toBe("Session usage, last 3 days: low 5%, high 62%, latest 40%");
    expect(screen.getByText("5–62%")).toBeInTheDocument();
  });

  it("falls back to weekly when the latest point has no session", () => {
    render(Sparkline, { history: [pt(6, 30, 10), pt(1, null, 14)] });
    expect(screen.getByRole("img").getAttribute("aria-label")).toBe("Weekly usage, last 5 hours: low 10%, high 14%, latest 14%");
  });

  it("covers the stored week", () => {
    render(Sparkline, { history: [pt(168, 1, 1), pt(0, 2, 2)] });
    expect(screen.getByText("Session usage, last 7 days")).toBeInTheDocument();
  });
});
