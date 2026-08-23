//! Binary entry point; delegates to the [`sfxrs::ui`] desktop application.

fn main() -> eframe::Result<()> {
    sfxrs::ui::run()
}
