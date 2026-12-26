//! `sfxrs` is a cross-platform, Rust port of the classic
//! [sfxr](https://www.drpetter.se/project_sfxr.html) sound-effect generator.
//!
//! The crate is organized around a small pipeline:
//! - [`params`] defines the 24 synthesis parameters that fully describe a sound.
//! - [`synth`] turns those parameters into a stream of PCM float samples.
//! - [`presets`] generates, randomizes, and mutates parameter sets (including
//!   the seven classic sfxr sound categories).
//! - [`audio`] renders sounds offline and plays them back or exports them to WAV.
//! - [`project`] (de)serializes parameter sets and export settings to/from JSON.
//! - [`ui`] hosts the `eframe`/`egui` desktop application that ties everything
//!   together.
//!
//! Most consumers only need [`params::SoundParams`] plus [`audio::render_sound`]
//! or [`audio::export_wav`]; the [`ui`] module is the binary entry point used by
//! `sfxrs`'s `main.rs`.

pub mod audio;
pub mod cli;
pub mod params;
pub mod presets;
pub mod project;
pub mod synth;
#[cfg(feature = "gui")]
pub mod ui;
