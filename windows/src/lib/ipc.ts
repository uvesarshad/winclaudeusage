// FROZEN CONTRACT (wave 0): one wrapper per Rust command (src-tauri/src/commands.rs)
// plus the state subscription. Components call these, never `invoke` directly,
// so tests can mock this module.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppState, SettingsPatch } from "./types";

export const STATE_EVENT = "state-changed";

export const getState = () => invoke<AppState>("get_state");
export const refresh = () => invoke<void>("refresh");
export const saveCookie = (cookie: string) => invoke<void>("save_cookie", { cookie });
export const clearCookie = () => invoke<void>("clear_cookie");
export const setSetting = (patch: SettingsPatch) => invoke<void>("set_setting", { patch });
export const toggleComponent = (id: string) => invoke<void>("toggle_component", { id });
export const testNotification = () => invoke<void>("test_notification");
export const dismissBanner = () => invoke<void>("dismiss_banner");
export const dismissPinTip = () => invoke<void>("dismiss_pin_tip");
export const openUrl = (url: string) => invoke<void>("open_url", { url });
export const installUpdate = () => invoke<void>("install_update");
export const flyoutResize = (height: number) => invoke<void>("flyout_resize", { height });
export const hideFlyout = () => invoke<void>("hide_flyout");
export const quitApp = () => invoke<void>("quit_app");
export const startSignIn = () => invoke<void>("start_sign_in");
export const addAccount = () => invoke<void>("add_account");
export const switchAccount = (id: string) => invoke<void>("switch_account", { id });
export const removeAccount = (id: string) => invoke<void>("remove_account", { id });
export const renameAccount = (id: string, label: string) => invoke<void>("rename_account", { id, label });

/** Rust showed the flyout; payload is the taskbar edge it opened from. */
export function onShown(cb: (edge: string) => void): Promise<UnlistenFn> {
  return listen<string>("flyout-shown", (e) => cb(e.payload));
}

/** Rust is about to hide the flyout (after a short close animation). */
export function onHiding(cb: () => void): Promise<UnlistenFn> {
  return listen<null>("flyout-hiding", () => cb());
}

export function onState(cb: (s: AppState) => void): Promise<UnlistenFn> {
  return listen<AppState>(STATE_EVENT, (e) => cb(e.payload));
}
