//! Project file format: versioned JSON persistence for [`SoundParams`] and
//! [`ExportSettings`].
//!
//! Only the current [`PROJECT_VERSION`] is accepted; this is a deliberate
//! break from the original sfxr binary `.sfs` format rather than an attempt
//! at compatibility.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::params::{ExportSettings, SoundParams};

/// Current on-disk project format version.
///
/// Bump this and extend `Project::from_raw` when the schema changes in a
/// way that requires migration.
pub const PROJECT_VERSION: u32 = 1;

/// Errors returned when loading or saving a [`Project`].
#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("unsupported project version {found}, expected {expected}")]
    UnsupportedVersion { found: u32, expected: u32 },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// A saved sound: synthesis parameters plus the export format to use for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    pub version: u32,
    pub sound: SoundParams,
    pub export: ExportSettings,
}

impl Project {
    /// Creates a new project at the current format version, with default
    /// export settings.
    pub fn new(sound: SoundParams) -> Self {
        Self {
            version: PROJECT_VERSION,
            sound,
            export: ExportSettings::default(),
        }
    }

    /// Returns an error unless `version` matches [`PROJECT_VERSION`].
    pub fn validate_version(version: u32) -> Result<(), ProjectError> {
        if version == PROJECT_VERSION {
            Ok(())
        } else {
            Err(ProjectError::UnsupportedVersion {
                found: version,
                expected: PROJECT_VERSION,
            })
        }
    }

    /// Returns an error unless `self.version` matches [`PROJECT_VERSION`].
    pub fn validate(&self) -> Result<(), ProjectError> {
        Self::validate_version(self.version)
    }

    /// Parses a project from a JSON string, rejecting unsupported versions.
    pub fn from_json_str(json: &str) -> Result<Self, ProjectError> {
        let raw: RawProject = serde_json::from_str(json)?;
        Self::from_raw(raw)
    }

    /// Serializes the project to a pretty-printed JSON string.
    ///
    /// Fails if `self.version` is not [`PROJECT_VERSION`].
    pub fn to_json_string(&self) -> Result<String, ProjectError> {
        self.validate()?;
        Ok(serde_json::to_string_pretty(self)?)
    }

    fn from_raw(raw: RawProject) -> Result<Self, ProjectError> {
        Self::validate_version(raw.version)?;
        Ok(Self {
            version: raw.version,
            sound: raw.sound,
            export: raw.export,
        })
    }
}

impl Default for Project {
    fn default() -> Self {
        Self::new(SoundParams::default())
    }
}

impl<'de> Deserialize<'de> for Project {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawProject::deserialize(deserializer)?;
        Self::from_raw(raw).map_err(serde::de::Error::custom)
    }
}

/// Wire format for [`Project`]; deserialized first so the version can be
/// validated before constructing a [`Project`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct RawProject {
    version: u32,
    #[serde(default)]
    sound: SoundParams,
    #[serde(default)]
    export: ExportSettings,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{PROJECT_VERSION, Project, ProjectError};
    use crate::params::{SoundParams, Waveform};

    #[test]
    fn project_roundtrip_json() {
        let project = Project::new(SoundParams {
            waveform: Waveform::Noise,
            base_freq: 0.42,
            env_sustain: 0.15,
            ..SoundParams::default()
        });

        let json = project.to_json_string().expect("serialize project");
        let decoded = Project::from_json_str(&json).expect("deserialize project");

        assert_eq!(decoded, project);
    }

    #[test]
    fn project_rejects_unsupported_versions() {
        let json = json!({
            "version": PROJECT_VERSION + 1,
            "sound": SoundParams::default(),
        })
        .to_string();

        let err = Project::from_json_str(&json).expect_err("expected version validation error");
        match err {
            ProjectError::UnsupportedVersion { found, expected } => {
                assert_eq!(found, PROJECT_VERSION + 1);
                assert_eq!(expected, PROJECT_VERSION);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn serde_deserialize_also_validates_version() {
        let json = json!({
            "version": PROJECT_VERSION,
            "sound": SoundParams::default(),
        })
        .to_string();

        let project: Project = serde_json::from_str(&json).expect("deserialize valid project");
        assert_eq!(project.version, PROJECT_VERSION);
    }
}
