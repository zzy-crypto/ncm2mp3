//! Conversion entry points shared by the command-line and Windows desktop apps.

mod cli;
mod config;
mod cover;
pub mod desktop;
mod i18n;
mod info;
mod pipeline;
mod tagger;
mod template;
mod terminal;
mod watch;

/// Run the command-line application using the current process arguments.
pub use terminal::run as run_cli;
