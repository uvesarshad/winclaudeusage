//! Platform-free logic for ClaudeUsageBar for Windows.
//!
//! Everything here is pure and unit-tested without Tauri: the data model, the
//! claude.ai/status/feed parsers, alert rules and tooltip text. The app crate
//! (`src-tauri`) does network, OS and disk work and calls into this crate.

pub mod alerts;
pub mod feed;
pub mod fmt;
pub mod history;
pub mod model;
pub mod parse;
pub mod settings;
pub mod state;
pub mod status;
