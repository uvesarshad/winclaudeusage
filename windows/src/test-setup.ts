import "@testing-library/jest-dom/vitest";
import { afterEach } from "vitest";
import { cleanup } from "@testing-library/svelte";

// Vitest globals are off, so testing-library can't register its own auto-cleanup.
afterEach(() => cleanup());
