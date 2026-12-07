//! Agent Bridge: configuración MCP e instrucciones por harness.

mod harness;
mod install;

pub use harness::{Format, HARNESSES, Harness, Scope, find};
pub use install::{Detection, InstallOptions, InstallReport, detect, home_dir, install, uninstall};
