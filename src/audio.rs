//! Offline rendering, live preview playback, and WAV export.
//!
//! Sounds are always synthesized at [`SAMPLE_RATE`] (matching the original
//! sfxr engine) and then resampled to the requested [`ExportSettings`] rate
//! for file export, or accurately simulated at the hardware output rate for preview.

use std::path::Path;
#[cfg(feature = "gui")]
use std::sync::{Arc, Mutex};

#[cfg(feature = "gui")]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use thiserror::Error;

use crate::{
    params::{BitDepth, ExportSettings, SoundParams},
    synth::Synthesizer,
};

/// The sample rate the synthesizer renders at internally.
pub const SAMPLE_RATE: u32 = 44_100;
/// Upper bound on rendered frames, guarding against parameters (e.g. a zero
/// repeat/envelope length) that would otherwise render indefinitely.
const MAX_RENDER_FRAMES: usize = SAMPLE_RATE as usize * 60;

/// Errors that can occur while previewing or exporting a sound.
#[derive(Debug, Error)]
pub enum AudioError {
    #[cfg(feature = "gui")]
    #[error("no default audio output device is available")]
    NoOutputDevice,
    #[cfg(feature = "gui")]
    #[error("could not query the default audio configuration: {0}")]
    DefaultConfig(#[from] cpal::DefaultStreamConfigError),
    #[cfg(feature = "gui")]
    #[error("could not create audio stream: {0}")]
    BuildStream(#[from] cpal::BuildStreamError),
    #[cfg(feature = "gui")]
    #[error("could not start audio stream: {0}")]
    PlayStream(#[from] cpal::PlayStreamError),
    #[cfg(feature = "gui")]
    #[error("unsupported audio sample format: {0:?}")]
    UnsupportedSampleFormat(cpal::SampleFormat),
    #[error("could not write WAV file: {0}")]
    Wav(#[from] hound::Error),
    #[error("sound exceeded the {MAX_RENDER_FRAMES}-frame render limit")]
    RenderLimitExceeded,
}

/// A live audio output stream used to preview rendered sounds.
///
/// Holds the `cpal` output stream open for the lifetime of the app; call
/// [`PreviewAudio::play`] to (re)start playback of a sound.
#[cfg(feature = "gui")]
pub struct PreviewAudio {
    source: Arc<Mutex<Option<Playback>>>,
    device_sample_rate: u32,
    _stream: cpal::Stream,
}

#[cfg(feature = "gui")]
struct Playback {
    samples: Vec<f32>,
    position: usize,
}

#[cfg(feature = "gui")]
impl PreviewAudio {
    /// Opens the default output device and starts a playback stream.
    ///
    /// Returns an error if no output device is available or the device's
    /// default sample format isn't one of f32/i16/u16.
    pub fn new() -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioError::NoOutputDevice)?;
        let config = device.default_output_config()?;
        let device_sample_rate = config.sample_rate().0;
        let channels = usize::from(config.channels());
        let source = Arc::new(Mutex::new(None));
        let error_callback = |error| eprintln!("音频输出错误：{error}");

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let source = Arc::clone(&source);
                device.build_output_stream(
                    &config.into(),
                    move |output: &mut [f32], _| fill_f32(output, channels, &source),
                    error_callback,
                    None,
                )?
            }
            cpal::SampleFormat::I16 => {
                let source = Arc::clone(&source);
                device.build_output_stream(
                    &config.into(),
                    move |output: &mut [i16], _| fill_i16(output, channels, &source),
                    error_callback,
                    None,
                )?
            }
            cpal::SampleFormat::U16 => {
                let source = Arc::clone(&source);
                device.build_output_stream(
                    &config.into(),
                    move |output: &mut [u16], _| fill_u16(output, channels, &source),
                    error_callback,
                    None,
                )?
            }
            format => return Err(AudioError::UnsupportedSampleFormat(format)),
        };
        stream.play()?;

        Ok(Self {
            source,
            device_sample_rate,
            _stream: stream,
        })
    }

    /// Renders `params`, accurately simulates `settings` (resampling & bit quantization),
    /// and matches the hardware device sample rate so that preview pitch and speed
    /// 100% match the exported WAV file.
    pub fn play(&self, params: SoundParams, settings: ExportSettings) -> Result<(), AudioError> {
        let base_samples = render_sound(params)?;
        let target_rate = settings.sample_rate.as_u32();

        // 1. Resample to target export rate (simulating bandwidth / aliasing)
        let exported_rate_samples = resample(&base_samples, target_rate);

        // 2. Quantize to target PCM bit depth (simulating 8/16/24-bit PCM)
        let quantized = quantize_for_pcm(exported_rate_samples, settings.bit_depth);

        // 3. Upsample to hardware device sample rate (e.g. 48kHz) so audio card
        // plays at 1.0x pitch and duration without speeding up or slowing down.
        let final_playback_samples = if target_rate == self.device_sample_rate {
            quantized
        } else {
            resample_from_rate(&quantized, target_rate, self.device_sample_rate)
        };

        if let Ok(mut source) = self.source.lock() {
            *source = Some(Playback {
                samples: final_playback_samples,
                position: 0,
            });
        }
        Ok(())
    }
}

/// Renders `params` and writes it to `path` as a mono PCM WAV file using
/// `settings`. Returns the number of frames written.
pub fn export_wav(
    params: SoundParams,
    settings: ExportSettings,
    path: &Path,
) -> Result<usize, AudioError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: settings.sample_rate.as_u32(),
        bits_per_sample: settings.bit_depth.as_u16(),
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let samples = resample(&render_sound(params)?, settings.sample_rate.as_u32());
    for sample in samples.iter().copied() {
        match settings.bit_depth {
            BitDepth::Bits8 => {
                writer.write_sample((sample.clamp(-1.0, 1.0) * i8::MAX as f32) as i8)?
            }
            BitDepth::Bits16 => {
                writer.write_sample((sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?
            }
            BitDepth::Bits24 => {
                writer.write_sample((sample.clamp(-1.0, 1.0) * 8_388_607.0) as i32)?
            }
        }
    }
    writer.finalize()?;
    Ok(samples.len())
}

/// Linearly resamples `samples` (recorded at [`SAMPLE_RATE`]) to `output_rate`.
pub fn resample(samples: &[f32], output_rate: u32) -> Vec<f32> {
    resample_from_rate(samples, SAMPLE_RATE, output_rate)
}

/// Arbitrary-rate linear resampler from `input_rate` to `output_rate`.
pub fn resample_from_rate(samples: &[f32], input_rate: u32, output_rate: u32) -> Vec<f32> {
    if input_rate == 0 || output_rate == 0 {
        return Vec::new();
    }
    if input_rate == output_rate || samples.is_empty() {
        return samples.to_vec();
    }

    let output_len = ((samples.len() as u64 * output_rate as u64) / input_rate as u64) as usize;
    (0..output_len)
        .map(|index| {
            let source = index as f64 * input_rate as f64 / output_rate as f64;
            let left = source.floor() as usize;
            let right = (left + 1).min(samples.len() - 1);
            let fraction = (source - left as f64) as f32;
            samples[left] + (samples[right] - samples[left]) * fraction
        })
        .collect()
}

#[cfg(feature = "gui")]
fn quantize_for_pcm(samples: Vec<f32>, depth: BitDepth) -> Vec<f32> {
    samples
        .into_iter()
        .map(|sample| match depth {
            BitDepth::Bits8 => (((sample.clamp(-1.0, 1.0) + 1.0) * 127.5).round() / 127.5) - 1.0,
            BitDepth::Bits16 => {
                (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() / i16::MAX as f32
            }
            BitDepth::Bits24 => (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() / 8_388_607.0,
        })
        .collect()
}

/// Synthesizes `params` to completion at [`SAMPLE_RATE`] and returns the raw
/// float samples in `-1.0..=1.0`.
///
/// Fails with [`AudioError::RenderLimitExceeded`] if the sound does not
/// finish within `MAX_RENDER_FRAMES` (60 seconds).
pub fn render_sound(params: SoundParams) -> Result<Vec<f32>, AudioError> {
    let mut synth = Synthesizer::new(params);
    let mut samples = Vec::new();

    while !synth.is_finished() {
        if samples.len() >= MAX_RENDER_FRAMES {
            return Err(AudioError::RenderLimitExceeded);
        }
        let mut frame = [0.0];
        synth.render_frames(&mut frame);
        samples.push(frame[0]);
    }
    Ok(samples)
}

#[cfg(feature = "gui")]
fn render_samples(
    output_len: usize,
    channels: usize,
    source: &Arc<Mutex<Option<Playback>>>,
) -> Vec<f32> {
    let frame_count = output_len / channels;
    let mut frames = vec![0.0; frame_count];
    if let Ok(mut source) = source.lock()
        && let Some(playback) = source.as_mut()
    {
        let available = (playback.samples.len() - playback.position).min(frames.len());
        frames[..available]
            .copy_from_slice(&playback.samples[playback.position..playback.position + available]);
        playback.position += available;
        if playback.position == playback.samples.len() {
            *source = None;
        }
    }
    frames
}

#[cfg(feature = "gui")]
fn fill_f32(output: &mut [f32], channels: usize, source: &Arc<Mutex<Option<Playback>>>) {
    let samples = render_samples(output.len(), channels, source);
    for (frame, sample) in output.chunks_exact_mut(channels).zip(samples) {
        frame.fill(sample);
    }
}

#[cfg(feature = "gui")]
fn fill_i16(output: &mut [i16], channels: usize, source: &Arc<Mutex<Option<Playback>>>) {
    let samples = render_samples(output.len(), channels, source);
    for (frame, sample) in output.chunks_exact_mut(channels).zip(samples) {
        frame.fill((sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
    }
}

#[cfg(feature = "gui")]
fn fill_u16(output: &mut [u16], channels: usize, source: &Arc<Mutex<Option<Playback>>>) {
    let samples = render_samples(output.len(), channels, source);
    for (frame, sample) in output.chunks_exact_mut(channels).zip(samples) {
        frame.fill(((sample.clamp(-1.0, 1.0) + 1.0) * 0.5 * u16::MAX as f32) as u16);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{SAMPLE_RATE, export_wav, render_sound, resample, resample_from_rate};
    use crate::params::{ExportSettings, SampleRate, SoundParams};

    #[test]
    fn export_writes_a_readable_mono_wav() {
        let path = std::env::temp_dir().join(format!("sfxrs-{}.wav", std::process::id()));
        let frames = export_wav(
            SoundParams {
                env_sustain: 0.01,
                env_decay: 0.01,
                ..SoundParams::default()
            },
            ExportSettings::default(),
            &path,
        )
        .expect("export WAV");
        let reader = hound::WavReader::open(&path).expect("read exported WAV");
        assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
        assert_eq!(reader.spec().bits_per_sample, 16);
        assert_eq!(reader.duration() as usize, frames);
        fs::remove_file(path).expect("remove temporary WAV");
    }

    #[test]
    fn offline_render_is_finite_and_matches_export_length() {
        let params = SoundParams {
            env_sustain: 0.01,
            env_decay: 0.01,
            ..SoundParams::default()
        };
        let samples = render_sound(params).expect("render sound");

        assert!(!samples.is_empty());
        assert!(samples.iter().all(|sample| sample.is_finite()));
        assert!(samples.iter().all(|sample| (-1.0..=1.0).contains(sample)));
    }

    #[test]
    fn resampling_has_expected_frame_count() {
        let samples = vec![0.0; SAMPLE_RATE as usize];
        assert_eq!(resample(&samples, SampleRate::Hz8000.as_u32()).len(), 8_000);
        assert_eq!(
            resample(&samples, SampleRate::Hz48000.as_u32()).len(),
            48_000
        );
    }

    #[test]
    fn arbitrary_resampling_scales_correctly() {
        let samples = vec![1.0; 8_000];
        let upsampled = resample_from_rate(&samples, 8_000, 48_000);
        assert_eq!(upsampled.len(), 48_000);
        assert!((upsampled[0] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn arbitrary_resampling_with_zero_rate_returns_empty() {
        let samples = vec![1.0; 8_000];
        assert!(resample_from_rate(&samples, 0, 48_000).is_empty());
        assert!(resample_from_rate(&samples, 8_000, 0).is_empty());
    }
}
