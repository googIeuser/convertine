//! Optional engines are processes, never linked GPL libraries or shell commands.
mod install;
mod inventory;
mod package;
pub use install::{AUTO_ENGINES, EngineInstallSpec, manifest};
mod manager;
mod process;
#[cfg(windows)]
mod windows;
pub use inventory::*;
pub use manager::*;
pub use process::*;

mod locations;
pub use locations::installation_dirs;
