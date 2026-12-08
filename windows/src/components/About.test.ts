import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, cleanup, screen, fireEvent } from "@testing-library/svelte";

vi.mock("../lib/ipc", () => ({ openUrl: vi.fn(() => Promise.resolve()) }));

import * as ipc from "../lib/ipc";
import About from "./About.svelte";

beforeEach(() => vi.clearAllMocks());
afterEach(() => cleanup());

describe("About", () => {
  it("credits the original app with version", () => {
    const { container } = render(About, { version: "1.2.3" });
    const text = container.textContent?.replace(/\s+/g, " ").trim();
    expect(text).toBe("ClaudeUsageBar for Windows 1.2.3 · Windows port of ClaudeUsageBar by Artzainnn · MIT licence");
  });

  it("links to the original repo and licence", async () => {
    render(About, { version: "1.0.0" });
    await fireEvent.click(screen.getByRole("button", { name: "ClaudeUsageBar by Artzainnn" }));
    expect(ipc.openUrl).toHaveBeenLastCalledWith("https://github.com/Artzainnn/ClaudeUsageBar");
    await fireEvent.click(screen.getByRole("button", { name: "MIT licence" }));
    expect(ipc.openUrl).toHaveBeenLastCalledWith("https://github.com/Artzainnn/ClaudeUsageBar/blob/main/LICENSE");
  });

  it("has no donate or coffee link", () => {
    const { container } = render(About, { version: "1.0.0" });
    expect(container.innerHTML.toLowerCase()).not.toMatch(/coffee|donate|stripe/);
  });
});
