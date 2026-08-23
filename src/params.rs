//! Synthesis parameters and export/format settings.
//!
//! [`SoundParams`] mirrors the 24 sliders from the original sfxr tool; its
//! `Default` impl matches sfxr's "reset" preset. [`ExportSettings`] captures
//! the WAV sample rate and bit depth used when rendering audio.

use serde::{Deserialize, Serialize};

/// Oscillator shape used to generate the raw waveform before envelope,
/// vibrato, and filtering are applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Waveform {
    #[default]
    Square,
    Sawtooth,
    Sine,
    Noise,
}

/// WAV export sample rate, in Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SampleRate {
    #[serde(rename = "8000")]
    Hz8000,
    #[serde(rename = "11025")]
    Hz11025,
    #[serde(rename = "16000")]
    Hz16000,
    #[serde(rename = "22050")]
    Hz22050,
    #[serde(rename = "24000")]
    Hz24000,
    #[serde(rename = "32000")]
    Hz32000,
    #[serde(rename = "44100")]
    Hz44100,
    #[serde(rename = "48000")]
    Hz48000,
}

impl SampleRate {
    /// All supported sample rates, in ascending order.
    pub const ALL: [Self; 8] = [
        Self::Hz8000,
        Self::Hz11025,
        Self::Hz16000,
        Self::Hz22050,
        Self::Hz24000,
        Self::Hz32000,
        Self::Hz44100,
        Self::Hz48000,
    ];

    /// Returns the sample rate in Hz.
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Hz8000 => 8_000,
            Self::Hz11025 => 11_025,
            Self::Hz16000 => 16_000,
            Self::Hz22050 => 22_050,
            Self::Hz24000 => 24_000,
            Self::Hz32000 => 32_000,
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
        }
    }
}

/// WAV export bit depth, for signed integer PCM samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BitDepth {
    Bits8,
    Bits16,
    Bits24,
}

impl BitDepth {
    /// All supported bit depths, in ascending order.
    pub const ALL: [Self; 3] = [Self::Bits8, Self::Bits16, Self::Bits24];

    /// Returns the bit depth in bits.
    pub const fn as_u16(self) -> u16 {
        match self {
            Self::Bits8 => 8,
            Self::Bits16 => 16,
            Self::Bits24 => 24,
        }
    }
}

/// WAV export format: sample rate and bit depth.
///
/// Stored alongside a [`Project`](crate::project::Project) so a saved sound
/// always re-exports with the same format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    pub sample_rate: SampleRate,
    pub bit_depth: BitDepth,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            sample_rate: SampleRate::Hz44100,
            bit_depth: BitDepth::Bits16,
        }
    }
}

impl Waveform {
    /// All waveform shapes, in the order shown in the UI.
    pub const ALL: [Self; 4] = [Self::Square, Self::Sawtooth, Self::Sine, Self::Noise];
}

/// The full set of parameters that describe a single sfxr sound.
///
/// This is the value type passed to [`Synthesizer::new`](crate::synth::Synthesizer::new)
/// and rendered by [`render_sound`](crate::audio::render_sound). All ramp/sweep
/// fields are unitless coefficients in roughly the `-1.0..=1.0` range, matching
/// the original sfxr parameter scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundParams {
    pub waveform: Waveform,
    pub sound_vol: f32,
    pub base_freq: f32,
    pub freq_limit: f32,
    pub freq_ramp: f32,
    pub freq_dramp: f32,
    pub duty: f32,
    pub duty_ramp: f32,
    pub vib_strength: f32,
    pub vib_speed: f32,
    pub vib_delay: f32,
    pub env_attack: f32,
    pub env_sustain: f32,
    pub env_decay: f32,
    pub env_punch: f32,
    pub filter_on: bool,
    pub lpf_resonance: f32,
    pub lpf_freq: f32,
    pub lpf_ramp: f32,
    pub hpf_freq: f32,
    pub hpf_ramp: f32,
    pub pha_offset: f32,
    pub pha_ramp: f32,
    pub repeat_speed: f32,
    pub arp_speed: f32,
    pub arp_mod: f32,
}

impl Default for SoundParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Square,
            sound_vol: 1.0,
            base_freq: 0.3,
            freq_limit: 0.0,
            freq_ramp: 0.0,
            freq_dramp: 0.0,
            duty: 0.0,
            duty_ramp: 0.0,
            vib_strength: 0.0,
            vib_speed: 0.0,
            vib_delay: 0.0,
            env_attack: 0.0,
            env_sustain: 0.3,
            env_decay: 0.4,
            env_punch: 0.0,
            filter_on: false,
            lpf_resonance: 0.0,
            lpf_freq: 1.0,
            lpf_ramp: 0.0,
            hpf_freq: 0.0,
            hpf_ramp: 0.0,
            pha_offset: 0.0,
            pha_ramp: 0.0,
            repeat_speed: 0.0,
            arp_speed: 0.0,
            arp_mod: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SoundParams, Waveform};

    #[test]
    fn defaults_match_sfxr_reset_params() {
        let params = SoundParams::default();

        assert_eq!(params.waveform, Waveform::Square);
        assert_eq!(params.sound_vol, 1.0);
        assert_eq!(params.base_freq, 0.3);
        assert_eq!(params.freq_limit, 0.0);
        assert_eq!(params.freq_ramp, 0.0);
        assert_eq!(params.freq_dramp, 0.0);
        assert_eq!(params.duty, 0.0);
        assert_eq!(params.duty_ramp, 0.0);
        assert_eq!(params.vib_strength, 0.0);
        assert_eq!(params.vib_speed, 0.0);
        assert_eq!(params.vib_delay, 0.0);
        assert_eq!(params.env_attack, 0.0);
        assert_eq!(params.env_sustain, 0.3);
        assert_eq!(params.env_decay, 0.4);
        assert_eq!(params.env_punch, 0.0);
        assert!(!params.filter_on);
        assert_eq!(params.lpf_resonance, 0.0);
        assert_eq!(params.lpf_freq, 1.0);
        assert_eq!(params.lpf_ramp, 0.0);
        assert_eq!(params.hpf_freq, 0.0);
        assert_eq!(params.hpf_ramp, 0.0);
        assert_eq!(params.pha_offset, 0.0);
        assert_eq!(params.pha_ramp, 0.0);
        assert_eq!(params.repeat_speed, 0.0);
        assert_eq!(params.arp_speed, 0.0);
        assert_eq!(params.arp_mod, 0.0);
        assert_eq!(Waveform::ALL.len(), 4);
    }
}
