//! Agent Bridge: configuración MCP, hooks y skills por harness.

mod config;
mod harness;
mod hooks;
mod install;
mod skills;

pub use harness::{Format, HARNESSES, Harness, HookStyle, HookSupport, Scope, find};
pub use install::{
    Detection, EnvPaths, InstallOptions, InstallReport, InstalledState, detect, home_dir, install,
    installed, uninstall,
};
