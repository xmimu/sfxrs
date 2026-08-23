//! Binary entry point; delegates to the [`sfxrs::ui`] desktop application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    sfxrs::ui::run()
}
