// Keyboard-shortcut capture helpers for Settings > Keyboard shortcut. Pure; no Tauri.
//
// Accelerators use the spelling Rust's hotkey module (src-tauri/src/hotkey.rs)
// produces and accepts: modifiers in the order Ctrl+Alt+Shift+Win, then one key
// named like the DOM `KeyboardEvent.code` with "Key"/"Digit" stripped ("U", "1",
// "F5", "Space", "ArrowUp", "PageDown", "Backquote", "Numpad1"). Using `e.code`
// (the physical key) rather than `e.key` keeps the combo stable across keyboard
// layouts and unaffected by Shift/AltGr changing the produced character.

export type ModifierName = "Ctrl" | "Alt" | "Shift" | "Win";

const MODIFIER_ORDER: ModifierName[] = ["Ctrl", "Alt", "Shift", "Win"];

/** Codes that are modifiers on their own; pressing only these yields no combo. */
const MODIFIER_CODES = new Set([
  "ControlLeft", "ControlRight", "AltLeft", "AltRight", "ShiftLeft", "ShiftRight",
  "MetaLeft", "MetaRight", "OSLeft", "OSRight", "CapsLock", "NumLock", "ScrollLock", "Fn",
]);

/** Non-letter/digit/F-key codes the global-shortcut plugin can register. */
const NAMED_KEYS = new Set([
  "Space", "Enter", "Backspace",
  "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
  "Home", "End", "PageUp", "PageDown", "Insert", "Delete",
  "Backquote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash",
  "Semicolon", "Quote", "Comma", "Period", "Slash",
  "PrintScreen", "Pause",
  "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal", "NumpadEnter",
]);

/** Map a DOM `code` to the accelerator key token, or null when unsupported. */
export function keyFromCode(code: string): string | null {
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1];
  m = /^Digit([0-9])$/.exec(code);
  if (m) return m[1];
  m = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (m) return code;
  if (/^Numpad[0-9]$/.test(code)) return code;
  return NAMED_KEYS.has(code) ? code : null;
}

type KeyLike = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/**
 * Build an accelerator such as "Ctrl+Alt+U" from a keydown event. Null for
 * modifier-only presses and keys the hotkey plugin can't register. It does not
 * enforce "needs Ctrl, Alt or Win" — see `hasRequiredModifier`.
 */
export function fromKeyboardEvent(e: KeyLike): string | null {
  if (MODIFIER_CODES.has(e.code)) return null;
  const key = keyFromCode(e.code);
  if (!key) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Win");
  parts.push(key);
  return parts.join("+");
}

interface Parsed { mods: Set<ModifierName>; key: string | null }

function modifierOf(token: string): ModifierName | null {
  switch (token.toLowerCase()) {
    case "ctrl": case "control": case "commandorcontrol": case "commandorctrl":
    case "cmdorctrl": case "cmdorcontrol":
      return "Ctrl";
    case "alt": case "option":
      return "Alt";
    case "shift":
      return "Shift";
    case "win": case "windows": case "super": case "meta": case "cmd": case "command":
      return "Win";
    default:
      return null;
  }
}

function parse(accel: string): Parsed {
  const mods = new Set<ModifierName>();
  let key: string | null = null;
  for (const raw of accel.split("+")) {
    const token = raw.trim();
    if (!token) continue;
    const mod = modifierOf(token);
    if (mod) mods.add(mod);
    else key = token;
  }
  return { mods, key };
}

/** Rust refuses combos without Ctrl, Alt or Win (Shift alone would eat typing). */
export function hasRequiredModifier(accel: string): boolean {
  const { mods, key } = parse(accel);
  return key !== null && (mods.has("Ctrl") || mods.has("Alt") || mods.has("Win"));
}

const KEY_LABELS: Record<string, string> = {
  ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
  PageUp: "Page Up", PageDown: "Page Down", PrintScreen: "Print Screen",
  Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/",
  NumpadAdd: "Num +", NumpadSubtract: "Num -", NumpadMultiply: "Num *",
  NumpadDivide: "Num /", NumpadDecimal: "Num .", NumpadEnter: "Num Enter",
  Space: "Space", Esc: "Esc", Escape: "Esc",
};

// Accelerators are case-insensitive ("super+space"), so look labels up lowercased.
const KEY_LABELS_LOWER = new Map(Object.entries(KEY_LABELS).map(([k, v]) => [k.toLowerCase(), v]));

function keyLabel(key: string): string {
  const m = /^(?:Key|Digit)([A-Z0-9])$/i.exec(key);
  if (m) return m[1].toUpperCase();
  const num = /^Numpad([0-9])$/i.exec(key);
  if (num) return `Num ${num[1]}`;
  const named = KEY_LABELS_LOWER.get(key.toLowerCase());
  if (named) return named;
  if (key.length === 1) return key.toUpperCase();
  if (/^f\d{1,2}$/i.test(key)) return key.toUpperCase();
  return key;
}

/** Keycap labels in canonical order: "Ctrl+Alt+U" → ["Ctrl", "Alt", "U"]. */
export function display(accel: string): string[] {
  const { mods, key } = parse(accel);
  const caps: string[] = MODIFIER_ORDER.filter((m) => mods.has(m));
  if (key) caps.push(keyLabel(key));
  return caps;
}
