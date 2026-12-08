import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import UsageBar from "./UsageBar.svelte";

afterEach(cleanup);

const pace = { expected: 0.41, tooltip: "On pace: 40% used, 41% expected by now" };

describe("UsageBar", () => {
  it("is an accessible progressbar", () => {
    render(UsageBar, { value: 0.4, band: "green", label: "Weekly (7 day)" });
    const bar = screen.getByRole("progressbar", { name: "Weekly (7 day)" });
    expect(bar).toHaveAttribute("aria-valuenow", "40");
    expect(bar).toHaveAttribute("aria-valuemin", "0");
    expect(bar).toHaveAttribute("aria-valuemax", "100");
  });

  it("clamps the fill to the track", () => {
    render(UsageBar, { value: 1.7, band: "red" });
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "100");
  });

  it("shows the pace tooltip on hover anywhere on the bar", async () => {
    render(UsageBar, { value: 0.4, band: "green", pace, label: "Weekly (7 day)" });
    expect(screen.getByTestId("pace-tick")).toBeInTheDocument();
    expect(screen.queryByRole("tooltip")).toBeNull();
    const wrapper = screen.getByRole("progressbar").parentElement!;
    await fireEvent.mouseEnter(wrapper);
    expect(screen.getByRole("tooltip")).toHaveTextContent(pace.tooltip);
    await fireEvent.mouseLeave(wrapper);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("carries the pace text for screen readers", () => {
    render(UsageBar, { value: 0.4, band: "green", pace });
    expect(screen.getByRole("progressbar").getAttribute("aria-valuetext")).toContain("On pace");
  });

  it("has no tick or tooltip without a pace marker", async () => {
    render(UsageBar, { value: 0.4, band: "green" });
    expect(screen.queryByTestId("pace-tick")).toBeNull();
    await fireEvent.mouseEnter(screen.getByRole("progressbar").parentElement!);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
