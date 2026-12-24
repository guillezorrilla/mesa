//! Helpers every domain shares: JSON, YAML, TOML and regexes as JavaScript reads them, processes, state files, locks, time, HTTP, and what a Mac and Linux do each their way: secrets and services.

pub mod assets;
pub mod file_ends;
pub mod calendar;
pub mod file_ends;
pub mod formats;
pub mod hash;
pub(crate) mod interrupt;
pub mod keychain;
pub mod launch_agent;
pub mod local_time;
pub mod locked;
pub mod net;
pub mod process;
pub mod programs;
pub mod random;
pub mod self_path;
pub mod state;
pub mod system;
pub(crate) mod temp_files;
pub mod text;
pub mod text_file;
