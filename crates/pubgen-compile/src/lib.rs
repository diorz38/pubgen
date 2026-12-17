//! `pubgen-compile`: the headless publication compiler.
//!
//! One implementation of generation that runs with no window. It opens a `.pubgen`
//! container, stages its content on disk, drives `designcraft-engine` commands
//! through a [`CompileHost`], runs the publication preflight as a gate, and writes
//! a [`pubgen_core::CompileReport`].
//!
//! The GUI never owns generation: `ui-egui` is expected to call this crate, so a
//! page the CLI cannot build is a page the app cannot build either.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod build;
mod chart;
pub mod cover;
pub mod executor;
pub mod host;
pub mod stage;
mod table;

pub use build::{
    BuildError, BuildOptions, PdfStandard, PrintOptions, build_project, preview_addon_project, preview_addon_project_with_sample, report_to_json,
};
pub use executor::{ExecOutcome, execute_plan, execute_project, execute_project_with_addons};
pub use host::{CompileHost, HeadlessHost};
pub use stage::StagedProject;
