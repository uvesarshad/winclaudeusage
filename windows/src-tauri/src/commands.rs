//! UI → Rust commands. FROZEN CONTRACT (wave 0): names and argument shapes are
//! mirrored in `windows/src/lib/ipc.ts`. Each one delegates to the engine.

use cub_core::settings::SettingsPatch;
use cub_core::state::AppState;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::engine::Engine;
use crate::{flyout, signin, updater};

/// Hosts `open_url` will open (exact or subdomain), https only.
const OPEN_URL_HOSTS: &[&str] = &[
    "claude.ai",
    "claude.com",
    "anthropic.com",
    "github.com",
    "claudeusagebar.com",
];

#[tauri::command]
pub fn get_state(app: AppHandle) -> AppState {
    Engine::get(&app).snapshot()
}

#[tauri::command]
pub fn refresh(app: AppHandle) {
    Engine::get(&app).refresh_all();
}

#[tauri::command]
pub fn save_cookie(app: AppHandle, cookie: String) -> Result<(), String> {
    Engine::get(&app).save_cookie(&cookie)
}

#[tauri::command]
pub fn clear_cookie(app: AppHandle) -> Result<(), String> {
    Engine::get(&app).clear_cookie()
}

#[tauri::command]
pub fn set_setting(app: AppHandle, patch: SettingsPatch) -> Result<(), String> {
    Engine::get(&app).set_settings(patch)
}

#[tauri::command]
pub fn toggle_component(app: AppHandle, id: String) {
    Engine::get(&app).toggle_component(&id);
}

#[tauri::command]
pub fn test_notification(app: AppHandle) {
    Engine::get(&app).test_notification();
}

#[tauri::command]
pub fn dismiss_banner(app: AppHandle) {
    Engine::get(&app).dismiss_banner();
}

#[tauri::command]
pub fn dismiss_pin_tip(app: AppHandle) {
    Engine::get(&app).dismiss_pin_tip();
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !is_openable(&url) {
        return Err("That link isn't allowed".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

pub fn is_openable(raw: &str) -> bool {
    let Ok(u) = url::Url::parse(raw) else {
        return false;
    };
    if u.scheme() != "https" {
        return false;
    }
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    OPEN_URL_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

/// UI reports its content height (CSS px) so the window can fit it.
#[tauri::command]
pub fn flyout_resize(app: AppHandle, height: f64) {
    flyout::set_content_height(&app, height);
}

#[tauri::command]
pub fn hide_flyout(app: AppHandle) {
    flyout::hide(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn start_sign_in(app: AppHandle) -> Result<(), String> {
    signin::start(&app)
}

#[tauri::command]
pub fn add_account(app: AppHandle) {
    Engine::get(&app).add_account();
}

#[tauri::command]
pub fn switch_account(app: AppHandle, id: String) -> Result<(), String> {
    Engine::get(&app).switch_account(&id)
}

#[tauri::command]
pub fn remove_account(app: AppHandle, id: String) -> Result<(), String> {
    Engine::get(&app).remove_account(&id)
}

#[tauri::command]
pub fn rename_account(app: AppHandle, id: String, label: String) -> Result<(), String> {
    Engine::get(&app).rename_account(&id, &label)
}

#[cfg(test)]
mod tests {
    use super::is_openable;

    #[test]
    fn open_url_allowlist() {
        assert!(is_openable("https://claude.ai/new#settings/usage"));
        assert!(is_openable("https://status.claude.com"));
        assert!(is_openable("https://github.com/x/y"));
        assert!(!is_openable("http://claude.ai"));
        assert!(!is_openable("https://evilclaude.ai"));
        assert!(!is_openable("file:///c:/windows"));
    }
}
