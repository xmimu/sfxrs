//! Command-line interface for headless sound generation and project inspection.
use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand, ValueEnum};
use rand::{SeedableRng, rngs::StdRng};
use thiserror::Error;

use crate::{
    audio::{AudioError, export_wav},
    params::{BitDepth, ExportSettings, SampleRate},
    presets::{PresetCategory, generate, mutate, randomize},
    project::{Project, ProjectError},
};

#[derive(Debug, Parser)]
#[command(
    name = "sfxrs",
    version,
    about = "Generate sfxr sound effects from the command line"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Render a preset, random sound, or saved project to WAV.
    Render {
        /// Load sound parameters from a project JSON file.
        #[arg(long, conflicts_with_all = ["preset", "random", "mutate"])]
        project: Option<PathBuf>,
        /// Generate one of the classic sfxr categories.
        #[arg(long, value_enum, conflicts_with_all = ["random", "mutate"])]
        preset: Option<PresetArg>,
        /// Generate a fully randomized sound.
        #[arg(long, conflicts_with_all = ["mutate"])]
        random: bool,
        /// Mutate parameters loaded from a project JSON file.
        #[arg(long, value_name = "PROJECT.json", conflicts_with = "project")]
        mutate: Option<PathBuf>,
        /// Seed for reproducible preset, random, or mutate generation.
        #[arg(long)]
        seed: Option<u64>,
        /// Output WAV file path.
        #[arg(short, long)]
        output: PathBuf,
        /// WAV sample rate in Hz.
        #[arg(long, value_enum)]
        sample_rate: Option<RateArg>,
        /// WAV PCM bit depth.
        #[arg(long, value_enum)]
        bit_depth: Option<DepthArg>,
        /// Also save the generated sound parameters as a project JSON file.
        #[arg(long, value_name = "PROJECT.json")]
        save_project: Option<PathBuf>,
    },
    /// List the supported preset identifiers.
    Preset {
        #[command(subcommand)]
        command: PresetCommand,
    },
    /// Print a project file as normalized JSON.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
}

#[derive(Debug, Subcommand)]
enum PresetCommand {
    List,
}

#[derive(Debug, Subcommand)]
enum ProjectCommand {
    Show { project: PathBuf },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PresetArg {
    PickupCoin,
    LaserShoot,
    Explosion,
    Powerup,
    HitHurt,
    Jump,
    BlipSelect,
}

impl From<PresetArg> for PresetCategory {
    fn from(value: PresetArg) -> Self {
        match value {
            PresetArg::PickupCoin => Self::PickupCoin,
            PresetArg::LaserShoot => Self::LaserShoot,
            PresetArg::Explosion => Self::Explosion,
            PresetArg::Powerup => Self::Powerup,
            PresetArg::HitHurt => Self::HitHurt,
            PresetArg::Jump => Self::Jump,
            PresetArg::BlipSelect => Self::BlipSelect,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum RateArg {
    #[value(name = "8000")]
    Hz8000,
    #[value(name = "11025")]
    Hz11025,
    #[value(name = "16000")]
    Hz16000,
    #[value(name = "22050")]
    Hz22050,
    #[value(name = "24000")]
    Hz24000,
    #[value(name = "32000")]
    Hz32000,
    #[value(name = "44100")]
    Hz44100,
    #[value(name = "48000")]
    Hz48000,
}

impl From<RateArg> for SampleRate {
    fn from(value: RateArg) -> Self {
        match value {
            RateArg::Hz8000 => Self::Hz8000,
            RateArg::Hz11025 => Self::Hz11025,
            RateArg::Hz16000 => Self::Hz16000,
            RateArg::Hz22050 => Self::Hz22050,
            RateArg::Hz24000 => Self::Hz24000,
            RateArg::Hz32000 => Self::Hz32000,
            RateArg::Hz44100 => Self::Hz44100,
            RateArg::Hz48000 => Self::Hz48000,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DepthArg {
    #[value(name = "8")]
    Bits8,
    #[value(name = "16")]
    Bits16,
    #[value(name = "24")]
    Bits24,
}

impl From<DepthArg> for BitDepth {
    fn from(value: DepthArg) -> Self {
        match value {
            DepthArg::Bits8 => Self::Bits8,
            DepthArg::Bits16 => Self::Bits16,
            DepthArg::Bits24 => Self::Bits24,
        }
    }
}

#[derive(Debug, Error)]
enum CliError {
    #[error("choose exactly one of --project, --preset, --random, or --mutate")]
    MissingSource,
    #[error("choose exactly one of --project, --preset, --random, or --mutate")]
    MultipleSources,
    #[error("could not read project {path}: {source}")]
    ReadProject {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not write project {path}: {source}")]
    WriteProject {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Audio(#[from] AudioError),
}

pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let cli = match Cli::try_parse_from(std::iter::once(OsString::from("sfxrs")).chain(args)) {
        Ok(cli) => cli,
        Err(error) => {
            let code = if error.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
            let _ = error.print();
            return code;
        }
    };

    match execute(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sfxrs: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: Command) -> Result<(), CliError> {
    match command {
        Command::Preset {
            command: PresetCommand::List,
        } => {
            println!("pickup-coin\nlaser-shoot\nexplosion\npowerup\nhit-hurt\njump\nblip-select");
            Ok(())
        }
        Command::Project {
            command: ProjectCommand::Show { project },
        } => {
            let project = read_project(&project)?;
            println!("{}", project.to_json_string()?);
            Ok(())
        }
        Command::Render {
            project,
            preset,
            random,
            mutate: mutation,
            seed,
            output,
            sample_rate,
            bit_depth,
            save_project,
        } => {
            let source_count = usize::from(project.is_some())
                + usize::from(preset.is_some())
                + usize::from(random)
                + usize::from(mutation.is_some());
            if source_count == 0 {
                return Err(CliError::MissingSource);
            }
            if source_count > 1 {
                return Err(CliError::MultipleSources);
            }

            let mut rng = match seed {
                Some(seed) => StdRng::seed_from_u64(seed),
                None => StdRng::from_entropy(),
            };
            let mut export = ExportSettings::default();
            let sound = if let Some(path) = project {
                let loaded = read_project(&path)?;
                export = loaded.export;
                loaded.sound
            } else if let Some(path) = mutation {
                let loaded = read_project(&path)?;
                export = loaded.export;
                mutate(loaded.sound, &mut rng)
            } else if let Some(preset) = preset {
                generate(preset.into(), &mut rng)
            } else {
                randomize(&mut rng)
            };
            if let Some(rate) = sample_rate {
                export.sample_rate = rate.into();
            }
            if let Some(depth) = bit_depth {
                export.bit_depth = depth.into();
            }
            export_wav(sound, export, &output)?;
            if let Some(path) = save_project {
                let json = Project {
                    version: crate::project::PROJECT_VERSION,
                    sound,
                    export,
                }
                .to_json_string()?;
                std::fs::write(&path, json)
                    .map_err(|source| CliError::WriteProject { path, source })?;
            }
            eprintln!("Wrote {}", output.display());
            Ok(())
        }
    }
}

fn read_project(path: &PathBuf) -> Result<Project, CliError> {
    let json = std::fs::read_to_string(path).map_err(|source| CliError::ReadProject {
        path: path.clone(),
        source,
    })?;
    Ok(Project::from_json_str(&json)?)
}
