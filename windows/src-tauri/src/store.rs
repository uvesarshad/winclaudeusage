//! On-disk JSON: settings + internal state in %APPDATA%\ClaudeUsageBar, usage
//! history in %LOCALAPPDATA%\ClaudeUsageBar. Writes are atomic (temp + rename).
//! A corrupt file is renamed to `*.corrupt` and defaults are used.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use std::path::PathBuf;

use cub_core::settings::{Persisted, Settings};
use cub_core::state::HistoryPoint;

/// %APPDATA%\ClaudeUsageBar (created on demand).
pub fn config_dir() -> PathBuf {
    todo!("wave 1: store")
}

/// %LOCALAPPDATA%\ClaudeUsageBar (created on demand).
pub fn local_dir() -> PathBuf {
    todo!("wave 1: store")
}

pub fn load_settings() -> Settings {
    todo!("wave 1: store")
}

pub fn save_settings(_s: &Settings) -> Result<(), String> {
    todo!("wave 1: store")
}

pub fn load_persisted() -> Persisted {
    todo!("wave 1: store")
}

pub fn save_persisted(_p: &Persisted) -> Result<(), String> {
    todo!("wave 1: store")
}

pub fn load_history() -> Vec<HistoryPoint> {
    todo!("wave 1: store")
}

pub fn save_history(_h: &[HistoryPoint]) -> Result<(), String> {
    todo!("wave 1: store")
}
