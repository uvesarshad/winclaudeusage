import { describe, it, expect, vi, afterEach } from "vitest";
import { render, cleanup, screen, fireEvent } from "@testing-library/svelte";

vi.mock("../lib/ipc", () => ({ dismissPinTip: vi.fn(() => Promise.resolve()) }));

import * as ipc from "../lib/ipc";
import PinTip from "./PinTip.svelte";

afterEach(() => cleanup());

describe("PinTip", () => {
  it("explains how to pin the icon", () => {
    render(PinTip);
    expect(
      screen.getByText("Keep usage in view: click the ^ arrow by the clock, then drag the ClaudeUsageBar icon onto the taskbar."),
    ).toBeInTheDocument();
  });

  it("Got it dismisses the tip", async () => {
    render(PinTip);
    await fireEvent.click(screen.getByRole("button", { name: "Got it" }));
    expect(ipc.dismissPinTip).toHaveBeenCalledOnce();
  });
});
