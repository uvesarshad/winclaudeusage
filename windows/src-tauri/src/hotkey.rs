//! Global hotkey (plan §7.6, R7): default Ctrl+Alt+U, rebindable, can be off.
//!
//! The press handler lives on the plugin builder in `lib.rs` (it toggles the flyout
//! for any shortcut we registered), so this module only parses and (re)registers.
//!
//! Accelerators use Tauri's syntax ("Ctrl+Alt+U"). We parse them ourselves rather
//! than handing the string to the plugin because the plugin does not know "Win" (it
//! wants "Super"), and because we want one canonical spelling for display:
//! modifiers in the order Ctrl+Alt+Shift+Win, then the key.
//!
//! FROZEN CONTRACT (wave 0): `apply`. `normalize` was added in wave 2.

use std::str::FromStr;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

const MSG_NEED_MODIFIER: &str = "Use at least Ctrl, Alt or Win with a key.";
const MSG_INVALID: &str = "That shortcut isn't valid.";

/// Unregister any previous shortcut, then register `accel` (when `enabled`) so that
/// pressing it toggles the flyout. Returns a user-facing error such as
/// "Ctrl+Alt+U is already used by another app. Pick another shortcut." when the
/// combo is taken or invalid. `Ok(false)` when disabled, `Ok(true)` when registered.
pub fn apply(app: &AppHandle, enabled: bool, accel: &str) -> Result<bool, String> {
    let shortcuts = app.global_shortcut();
    if let Err(e) = shortcuts.unregister_all() {
        log::warn!("hotkey: unregister_all failed: {e}");
    }
    if !enabled {
        return Ok(false);
    }

    let combo = validate(accel).map_err(str::to_string)?;
    let label = combo.label();
    match shortcuts.register(combo.shortcut()) {
        Ok(()) => {
            log::info!("hotkey: registered {label}");
            Ok(true)
        }
        Err(e) => {
            log::warn!("hotkey: could not register {label}: {e}");
            Err(format!(
                "{label} is already used by another app. Pick another shortcut."
            ))
        }
    }
}

/// Canonical spelling of an accelerator for display, e.g. "shift+ctrl+k" ->
/// "Ctrl+Shift+K". Modifier order is Ctrl+Alt+Shift+Win, then the key.
/// `None` when the string is not a valid accelerator (no key, two keys, unknown
/// key). It does not apply the "needs Ctrl, Alt or Win" rule; `apply` does.
// Not wired to a caller yet; the settings command adopts it in a later wave.
#[cfg_attr(not(test), allow(dead_code))]
pub fn normalize(accel: &str) -> Option<String> {
    parse(accel).map(|c| c.label())
}

/// A parsed accelerator: modifier flags plus exactly one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Combo {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key: Code,
}

impl Combo {
    fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(5);
        if self.ctrl {
            parts.push("Ctrl".into());
        }
        if self.alt {
            parts.push("Alt".into());
        }
        if self.shift {
            parts.push("Shift".into());
        }
        if self.win {
            parts.push("Win".into());
        }
        parts.push(key_label(self.key));
        parts.join("+")
    }

    fn shortcut(&self) -> Shortcut {
        let mut mods = Modifiers::empty();
        if self.ctrl {
            mods |= Modifiers::CONTROL;
        }
        if self.alt {
            mods |= Modifiers::ALT;
        }
        if self.shift {
            mods |= Modifiers::SHIFT;
        }
        if self.win {
            mods |= Modifiers::SUPER;
        }
        Shortcut::new(Some(mods), self.key)
    }
}

/// Parse and enforce the modifier rule; errors are the user-facing messages.
fn validate(accel: &str) -> Result<Combo, &'static str> {
    let combo = parse(accel).ok_or(MSG_INVALID)?;
    if !(combo.ctrl || combo.alt || combo.win) {
        return Err(MSG_NEED_MODIFIER);
    }
    Ok(combo)
}

/// Split on '+', case-insensitive. Modifiers may come in any order; exactly one
/// non-modifier token must be a key the shortcut plugin understands.
fn parse(accel: &str) -> Option<Combo> {
    let accel = accel.trim();
    if accel.is_empty() {
        return None;
    }
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    let mut key = None;
    for raw in accel.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            return None;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "commandorcontrol" | "commandorctrl" | "cmdorctrl"
            | "cmdorcontrol" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "win" | "windows" | "super" | "meta" | "cmd" | "command" => win = true,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(parse_key(token)?);
            }
        }
    }
    Some(Combo {
        ctrl,
        alt,
        shift,
        win,
        key: key?,
    })
}

/// Resolve a single key token with the plugin's own parser, so anything we accept
/// is something it can register.
fn parse_key(token: &str) -> Option<Code> {
    let parsed = Shortcut::from_str(token).ok()?;
    parsed.mods.is_empty().then_some(parsed.key)
}

/// Friendly key name that the plugin's parser accepts back: "K", "5", "F5",
/// "Space", "PageDown", "Numpad1"...
fn key_label(key: Code) -> String {
    let name = key.to_string();
    if let Some(letter) = name.strip_prefix("Key").filter(|s| s.len() == 1) {
        return letter.to_string();
    }
    if let Some(digit) = name.strip_prefix("Digit").filter(|s| s.len() == 1) {
        return digit.to_string();
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_orders_modifiers_and_cases_keys() {
        assert_eq!(normalize("Ctrl+Alt+U").as_deref(), Some("Ctrl+Alt+U"));
        assert_eq!(normalize("shift+ctrl+k").as_deref(), Some("Ctrl+Shift+K"));
        assert_eq!(
            normalize("Win+Shift+Alt+Control+f5").as_deref(),
            Some("Ctrl+Alt+Shift+Win+F5")
        );
        assert_eq!(normalize(" Ctrl + Alt + 7 ").as_deref(), Some("Ctrl+Alt+7"));
        assert_eq!(normalize("Super+space").as_deref(), Some("Win+Space"));
        assert_eq!(
            normalize("CommandOrControl+pagedown").as_deref(),
            Some("Ctrl+PageDown")
        );
        assert_eq!(normalize("Ctrl+Up").as_deref(), Some("Ctrl+ArrowUp"));
        assert_eq!(normalize("Alt+num1").as_deref(), Some("Alt+Numpad1"));
    }

    #[test]
    fn normalize_keeps_plain_keys_parseable() {
        // Display-only: the modifier rule is enforced by `validate`.
        assert_eq!(normalize("k").as_deref(), Some("K"));
        assert_eq!(normalize("Shift+K").as_deref(), Some("Shift+K"));
    }

    #[test]
    fn normalize_rejects_malformed() {
        for bad in [
            "",
            "   ",
            "Ctrl",
            "Ctrl+Alt",
            "Ctrl+K+J",
            "Ctrl++K",
            "Ctrl+",
            "+K",
            "Ctrl+Banana",
            "Hyper+K",
        ] {
            assert_eq!(normalize(bad), None, "{bad:?} should be invalid");
        }
    }

    #[test]
    fn normalized_output_reparses_to_same_shortcut() {
        for accel in [
            "Ctrl+Alt+U",
            "Ctrl+Shift+K",
            "Alt+Win+F12",
            "Ctrl+0",
            "Ctrl+Alt+Backquote",
            "Ctrl+Alt+Minus",
            "Ctrl+Escape",
            "Alt+NumpadAdd",
            "Ctrl+ArrowLeft",
        ] {
            let combo = parse(accel).expect(accel);
            let label = combo.label();
            assert_eq!(parse(&label), Some(combo), "{accel} -> {label}");
        }
    }

    #[test]
    fn validate_requires_a_real_modifier() {
        assert_eq!(validate("K"), Err(MSG_NEED_MODIFIER));
        assert_eq!(validate("Shift+K"), Err(MSG_NEED_MODIFIER));
        assert_eq!(validate("F5"), Err(MSG_NEED_MODIFIER));
        assert!(validate("Ctrl+K").is_ok());
        assert!(validate("Alt+Shift+K").is_ok());
        assert!(validate("Win+K").is_ok());
    }

    #[test]
    fn validate_reports_invalid_before_modifier_rule() {
        assert_eq!(validate("Banana"), Err(MSG_INVALID));
        assert_eq!(validate("Shift+Banana"), Err(MSG_INVALID));
        assert_eq!(validate("Ctrl+Alt"), Err(MSG_INVALID));
    }

    #[test]
    fn shortcut_maps_win_to_super() {
        let s = validate("Ctrl+Alt+Shift+Win+U").unwrap().shortcut();
        assert_eq!(
            s.mods,
            Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::SUPER
        );
        assert_eq!(s.key, Code::KeyU);
        // Same id the plugin would compute from its own string syntax.
        assert_eq!(
            s.id(),
            Shortcut::from_str("Ctrl+Alt+Shift+Super+U").unwrap().id()
        );
    }
}
