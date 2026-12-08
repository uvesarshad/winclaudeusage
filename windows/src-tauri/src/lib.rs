//! ClaudeUsageBar for Windows — app crate. See docs/windows/ARCHITECTURE.md.

mod api;
mod autostart;
mod commands;
mod engine;
mod flyout;
mod hotkey;
mod logging;
mod notify;
mod scheduler;
mod secrets;
mod signin;
mod store;
mod system;
mod tray;
mod tray_icon;
mod updater;
mod webfetch;

use tauri::{Manager, RunEvent};
use tauri_plugin_global_shortcut::ShortcutState;

use crate::engine::Engine;

pub fn run() {
    let app = tauri::Builder::default()
        // Must be first: a second launch hands over to the running app's flyout.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            flyout::show(app, None);
        }))
        .plugin(logging::plugin())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        flyout::toggle(app, None);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::refresh,
            commands::save_cookie,
            commands::clear_cookie,
            commands::set_setting,
            commands::toggle_component,
            commands::test_notification,
            commands::dismiss_banner,
            commands::dismiss_pin_tip,
            commands::open_url,
            commands::install_update,
            commands::flyout_resize,
            commands::hide_flyout,
            commands::quit_app,
            commands::start_sign_in,
            commands::add_account,
            commands::switch_account,
            commands::remove_account,
            commands::rename_account,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let engine = Engine::init(handle.clone());
            app.manage(engine.clone());

            flyout::create(&handle)?;
            tray::create(&handle)?;
            engine.refresh_system();
            let (enabled, accel) = {
                let s = engine.snapshot().settings;
                (s.shortcut_enabled, s.shortcut)
            };
            engine.apply_hotkey(enabled, &accel);
            engine.update_tray(true);
            scheduler::start(&handle);

            // First run without a cookie: open the flyout on the cookie panel.
            // Not when launched by autostart, to stay quiet at sign-in.
            let autostarted = std::env::args().any(|a| a == "--autostart");
            if !engine.snapshot().cookie.present && !autostarted {
                flyout::show(&handle, None);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building ClaudeUsageBar");

    app.run(|_app, event| {
        // A tray app keeps running with no visible window; only an explicit
        // exit (Quit, updater restart) ends it.
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}
