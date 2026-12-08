import { describe, expect, it } from "vitest";
import { display, fromKeyboardEvent, hasRequiredModifier, keyFromCode } from "./shortcut";

function ev(code: string, mods: { ctrl?: boolean; alt?: boolean; shift?: boolean; win?: boolean } = {}) {
  return {
    code,
    ctrlKey: !!mods.ctrl,
    altKey: !!mods.alt,
    shiftKey: !!mods.shift,
    metaKey: !!mods.win,
  };
}

describe("fromKeyboardEvent", () => {
  it("returns null for modifier-only presses", () => {
    for (const code of ["ControlLeft", "ControlRight", "AltLeft", "AltRight", "ShiftLeft", "MetaLeft", "MetaRight", "OSLeft"]) {
      expect(fromKeyboardEvent(ev(code, { ctrl: true, alt: true }))).toBeNull();
    }
  });

  it("builds Ctrl+Alt+U from KeyU", () => {
    expect(fromKeyboardEvent(ev("KeyU", { ctrl: true, alt: true }))).toBe("Ctrl+Alt+U");
  });

  it("orders modifiers Ctrl, Alt, Shift, Win", () => {
    expect(fromKeyboardEvent(ev("Space", { win: true, shift: true }))).toBe("Shift+Win+Space");
    expect(fromKeyboardEvent(ev("KeyK", { shift: true, ctrl: true }))).toBe("Ctrl+Shift+K");
    expect(fromKeyboardEvent(ev("KeyA", { win: true, shift: true, alt: true, ctrl: true }))).toBe("Ctrl+Alt+Shift+Win+A");
  });

  it("maps F-keys F1..F24", () => {
    expect(fromKeyboardEvent(ev("F9", { alt: true }))).toBe("Alt+F9");
    expect(fromKeyboardEvent(ev("F1", { ctrl: true }))).toBe("Ctrl+F1");
    expect(fromKeyboardEvent(ev("F24", { ctrl: true }))).toBe("Ctrl+F24");
    expect(fromKeyboardEvent(ev("F25", { ctrl: true }))).toBeNull();
  });

  it("maps digits and numpad digits", () => {
    expect(fromKeyboardEvent(ev("Digit1", { ctrl: true, alt: true }))).toBe("Ctrl+Alt+1");
    expect(fromKeyboardEvent(ev("Digit0", { win: true }))).toBe("Win+0");
    expect(fromKeyboardEvent(ev("Numpad5", { ctrl: true }))).toBe("Ctrl+Numpad5");
  });

  it("maps navigation and punctuation keys by code", () => {
    expect(fromKeyboardEvent(ev("ArrowUp", { ctrl: true }))).toBe("Ctrl+ArrowUp");
    expect(fromKeyboardEvent(ev("PageDown", { alt: true }))).toBe("Alt+PageDown");
    expect(fromKeyboardEvent(ev("Home", { ctrl: true }))).toBe("Ctrl+Home");
    expect(fromKeyboardEvent(ev("Insert", { ctrl: true }))).toBe("Ctrl+Insert");
    expect(fromKeyboardEvent(ev("Delete", { ctrl: true, alt: true }))).toBe("Ctrl+Alt+Delete");
    expect(fromKeyboardEvent(ev("Backquote", { ctrl: true }))).toBe("Ctrl+Backquote");
  });

  it("returns a combo without modifiers (validation is separate) and null for unknown keys", () => {
    expect(fromKeyboardEvent(ev("KeyU"))).toBe("U");
    expect(fromKeyboardEvent(ev("Escape", { ctrl: true }))).toBeNull();
    expect(fromKeyboardEvent(ev("Tab", { ctrl: true }))).toBeNull();
    expect(fromKeyboardEvent(ev("", { ctrl: true }))).toBeNull();
  });
});

describe("keyFromCode", () => {
  it("strips Key/Digit prefixes and keeps named keys", () => {
    expect(keyFromCode("KeyZ")).toBe("Z");
    expect(keyFromCode("Digit9")).toBe("9");
    expect(keyFromCode("Space")).toBe("Space");
    expect(keyFromCode("IntlBackslash")).toBeNull();
  });
});

describe("hasRequiredModifier", () => {
  it("needs Ctrl, Alt or Win plus a key", () => {
    expect(hasRequiredModifier("Ctrl+Alt+U")).toBe(true);
    expect(hasRequiredModifier("Win+Shift+Space")).toBe(true);
    expect(hasRequiredModifier("Alt+F9")).toBe(true);
    expect(hasRequiredModifier("Shift+K")).toBe(false);
    expect(hasRequiredModifier("K")).toBe(false);
    expect(hasRequiredModifier("Ctrl+Alt")).toBe(false);
  });
});

describe("display", () => {
  it("splits into keycaps", () => {
    expect(display("Ctrl+Alt+U")).toEqual(["Ctrl", "Alt", "U"]);
    expect(display("Win+Shift+Space")).toEqual(["Shift", "Win", "Space"]);
    expect(display("Alt+F9")).toEqual(["Alt", "F9"]);
  });

  it("normalises aliases, case and order", () => {
    expect(display("shift+control+k")).toEqual(["Ctrl", "Shift", "K"]);
    expect(display("Super+space")).toEqual(["Win", "Space"]);
    expect(display("CommandOrControl+KeyU")).toEqual(["Ctrl", "U"]);
  });

  it("gives friendly labels for named keys", () => {
    expect(display("Ctrl+ArrowUp")).toEqual(["Ctrl", "↑"]);
    expect(display("Ctrl+Backquote")).toEqual(["Ctrl", "`"]);
    expect(display("Alt+PageDown")).toEqual(["Alt", "Page Down"]);
    expect(display("Ctrl+Numpad1")).toEqual(["Ctrl", "Num 1"]);
    expect(display("Ctrl+Digit1")).toEqual(["Ctrl", "1"]);
  });

  it("is empty for an empty accelerator", () => {
    expect(display("")).toEqual([]);
  });
});
