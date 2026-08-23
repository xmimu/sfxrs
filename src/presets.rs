//! Preset generation, full randomization, and small parameter mutation.
//!
//! Ported directly from the original sfxr `ResetParams`/`GenerateXxx` and
//! `MutateParams` routines, including their reliance on a shared
//! `0..=range` PRNG helper (`frnd`) so the generated sounds match sfxr's
//! character for a given seed.

use rand::Rng;

use crate::params::{SoundParams, Waveform};

/// One of the seven classic sfxr sound categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetCategory {
    PickupCoin,
    LaserShoot,
    Explosion,
    Powerup,
    HitHurt,
    Jump,
    BlipSelect,
}

impl PresetCategory {
    /// All preset categories, in the order shown in the UI.
    pub const ALL: [Self; 7] = [
        Self::PickupCoin,
        Self::LaserShoot,
        Self::Explosion,
        Self::Powerup,
        Self::HitHurt,
        Self::Jump,
        Self::BlipSelect,
    ];
}

/// Generates a random sound in the given `category`, starting from default
/// parameters.
pub fn generate<R: Rng + ?Sized>(category: PresetCategory, rng: &mut R) -> SoundParams {
    let mut params = SoundParams::default();

    match category {
        PresetCategory::PickupCoin => {
            params.base_freq = 0.4 + frnd(rng, 0.5);
            params.env_attack = 0.0;
            params.env_sustain = frnd(rng, 0.1);
            params.env_decay = 0.1 + frnd(rng, 0.4);
            params.env_punch = 0.3 + frnd(rng, 0.3);
            if rnd(rng, 1) != 0 {
                params.arp_speed = 0.5 + frnd(rng, 0.2);
                params.arp_mod = 0.2 + frnd(rng, 0.4);
            }
        }
        PresetCategory::LaserShoot => {
            params.waveform = wave_from_index(rnd(rng, 2));
            if params.waveform == Waveform::Sine && rnd(rng, 1) != 0 {
                params.waveform = wave_from_index(rnd(rng, 1));
            }
            params.base_freq = 0.5 + frnd(rng, 0.5);
            params.freq_limit = (params.base_freq - 0.2 - frnd(rng, 0.6)).max(0.2);
            params.freq_ramp = -0.15 - frnd(rng, 0.2);
            if rnd(rng, 2) == 0 {
                params.base_freq = 0.3 + frnd(rng, 0.6);
                params.freq_limit = frnd(rng, 0.1);
                params.freq_ramp = -0.35 - frnd(rng, 0.3);
            }
            if rnd(rng, 1) != 0 {
                params.duty = frnd(rng, 0.5);
                params.duty_ramp = frnd(rng, 0.2);
            } else {
                params.duty = 0.4 + frnd(rng, 0.5);
                params.duty_ramp = -frnd(rng, 0.7);
            }
            params.env_attack = 0.0;
            params.env_sustain = 0.1 + frnd(rng, 0.2);
            params.env_decay = frnd(rng, 0.4);
            if rnd(rng, 1) != 0 {
                params.env_punch = frnd(rng, 0.3);
            }
            if rnd(rng, 2) == 0 {
                params.pha_offset = frnd(rng, 0.2);
                params.pha_ramp = -frnd(rng, 0.2);
            }
            if rnd(rng, 1) != 0 {
                params.hpf_freq = frnd(rng, 0.3);
            }
        }
        PresetCategory::Explosion => {
            params.waveform = Waveform::Noise;
            if rnd(rng, 1) != 0 {
                params.base_freq = 0.1 + frnd(rng, 0.4);
                params.freq_ramp = -0.1 + frnd(rng, 0.4);
            } else {
                params.base_freq = 0.2 + frnd(rng, 0.7);
                params.freq_ramp = -0.2 - frnd(rng, 0.2);
            }
            params.base_freq *= params.base_freq;
            if rnd(rng, 4) == 0 {
                params.freq_ramp = 0.0;
            }
            if rnd(rng, 2) == 0 {
                params.repeat_speed = 0.3 + frnd(rng, 0.5);
            }
            params.env_attack = 0.0;
            params.env_sustain = 0.1 + frnd(rng, 0.3);
            params.env_decay = frnd(rng, 0.5);
            if rnd(rng, 1) == 0 {
                params.pha_offset = -0.3 + frnd(rng, 0.9);
                params.pha_ramp = -frnd(rng, 0.3);
            }
            params.env_punch = 0.2 + frnd(rng, 0.6);
            if rnd(rng, 1) != 0 {
                params.vib_strength = frnd(rng, 0.7);
                params.vib_speed = frnd(rng, 0.6);
            }
            if rnd(rng, 2) == 0 {
                params.arp_speed = 0.6 + frnd(rng, 0.3);
                params.arp_mod = 0.8 - frnd(rng, 1.6);
            }
        }
        PresetCategory::Powerup => {
            if rnd(rng, 1) != 0 {
                params.waveform = Waveform::Sawtooth;
            } else {
                params.duty = frnd(rng, 0.6);
            }
            if rnd(rng, 1) != 0 {
                params.base_freq = 0.2 + frnd(rng, 0.3);
                params.freq_ramp = 0.1 + frnd(rng, 0.4);
                params.repeat_speed = 0.4 + frnd(rng, 0.4);
            } else {
                params.base_freq = 0.2 + frnd(rng, 0.3);
                params.freq_ramp = 0.05 + frnd(rng, 0.2);
                if rnd(rng, 1) != 0 {
                    params.vib_strength = frnd(rng, 0.7);
                    params.vib_speed = frnd(rng, 0.6);
                }
            }
            params.env_attack = 0.0;
            params.env_sustain = frnd(rng, 0.4);
            params.env_decay = 0.1 + frnd(rng, 0.4);
        }
        PresetCategory::HitHurt => {
            params.waveform = wave_from_index(rnd(rng, 2));
            if params.waveform == Waveform::Sine {
                params.waveform = Waveform::Noise;
            }
            if params.waveform == Waveform::Square {
                params.duty = frnd(rng, 0.6);
            }
            params.base_freq = 0.2 + frnd(rng, 0.6);
            params.freq_ramp = -0.3 - frnd(rng, 0.4);
            params.env_attack = 0.0;
            params.env_sustain = frnd(rng, 0.1);
            params.env_decay = 0.1 + frnd(rng, 0.2);
            if rnd(rng, 1) != 0 {
                params.hpf_freq = frnd(rng, 0.3);
            }
        }
        PresetCategory::Jump => {
            params.waveform = Waveform::Square;
            params.duty = frnd(rng, 0.6);
            params.base_freq = 0.3 + frnd(rng, 0.3);
            params.freq_ramp = 0.1 + frnd(rng, 0.2);
            params.env_attack = 0.0;
            params.env_sustain = 0.1 + frnd(rng, 0.3);
            params.env_decay = 0.1 + frnd(rng, 0.2);
            if rnd(rng, 1) != 0 {
                params.hpf_freq = frnd(rng, 0.3);
            }
            if rnd(rng, 1) != 0 {
                params.lpf_freq = 1.0 - frnd(rng, 0.6);
            }
        }
        PresetCategory::BlipSelect => {
            params.waveform = wave_from_index(rnd(rng, 1));
            if params.waveform == Waveform::Square {
                params.duty = frnd(rng, 0.6);
            }
            params.base_freq = 0.2 + frnd(rng, 0.4);
            params.env_attack = 0.0;
            params.env_sustain = 0.1 + frnd(rng, 0.1);
            params.env_decay = frnd(rng, 0.2);
            params.hpf_freq = 0.1;
        }
    }

    enable_filters_when_configured(&mut params);
    params
}

/// Generates a fully random sound (sfxr's "Randomize" button).
pub fn randomize<R: Rng + ?Sized>(rng: &mut R) -> SoundParams {
    let mut params = SoundParams::default();
    randomize_in_place(&mut params, rng);
    params
}

/// Randomizes every parameter of `params` in place, preserving `waveform`
/// and `sound_vol`.
pub fn randomize_in_place<R: Rng + ?Sized>(params: &mut SoundParams, rng: &mut R) {
    params.base_freq = (frnd(rng, 2.0) - 1.0).powi(2);
    if rnd(rng, 1) != 0 {
        params.base_freq = (frnd(rng, 2.0) - 1.0).powi(3) + 0.5;
    }
    params.freq_limit = 0.0;
    params.freq_ramp = (frnd(rng, 2.0) - 1.0).powi(5);
    if params.base_freq > 0.7 && params.freq_ramp > 0.2 {
        params.freq_ramp = -params.freq_ramp;
    }
    if params.base_freq < 0.2 && params.freq_ramp < -0.05 {
        params.freq_ramp = -params.freq_ramp;
    }
    params.freq_dramp = (frnd(rng, 2.0) - 1.0).powi(3);
    params.duty = frnd(rng, 2.0) - 1.0;
    params.duty_ramp = (frnd(rng, 2.0) - 1.0).powi(3);
    params.vib_strength = (frnd(rng, 2.0) - 1.0).powi(3);
    params.vib_speed = frnd(rng, 2.0) - 1.0;
    params.vib_delay = frnd(rng, 2.0) - 1.0;
    params.env_attack = (frnd(rng, 2.0) - 1.0).powi(3);
    params.env_sustain = (frnd(rng, 2.0) - 1.0).powi(2);
    params.env_decay = frnd(rng, 2.0) - 1.0;
    params.env_punch = frnd(rng, 0.8).powi(2);
    if params.env_attack + params.env_sustain + params.env_decay < 0.2 {
        params.env_sustain += 0.2 + frnd(rng, 0.3);
        params.env_decay += 0.2 + frnd(rng, 0.3);
    }
    params.lpf_resonance = frnd(rng, 2.0) - 1.0;
    params.lpf_freq = 1.0 - frnd(rng, 1.0).powi(3);
    params.lpf_ramp = (frnd(rng, 2.0) - 1.0).powi(3);
    if params.lpf_freq < 0.1 && params.lpf_ramp < -0.05 {
        params.lpf_ramp = -params.lpf_ramp;
    }
    params.hpf_freq = frnd(rng, 1.0).powi(5);
    params.hpf_ramp = (frnd(rng, 2.0) - 1.0).powi(5);
    params.pha_offset = (frnd(rng, 2.0) - 1.0).powi(3);
    params.pha_ramp = (frnd(rng, 2.0) - 1.0).powi(3);
    params.repeat_speed = frnd(rng, 2.0) - 1.0;
    params.arp_speed = frnd(rng, 2.0) - 1.0;
    params.arp_mod = frnd(rng, 2.0) - 1.0;
    enable_filters_when_configured(params);
}

/// Returns a copy of `params` with each parameter given a small chance of a
/// small random nudge (sfxr's "Mutate" button).
pub fn mutate<R: Rng + ?Sized>(params: SoundParams, rng: &mut R) -> SoundParams {
    let mut mutated = params;
    mutate_in_place(&mut mutated, rng);
    mutated
}

/// In-place version of [`mutate`].
pub fn mutate_in_place<R: Rng + ?Sized>(params: &mut SoundParams, rng: &mut R) {
    maybe_mutate(rng, &mut params.base_freq);
    maybe_mutate(rng, &mut params.freq_ramp);
    maybe_mutate(rng, &mut params.freq_dramp);
    maybe_mutate(rng, &mut params.duty);
    maybe_mutate(rng, &mut params.duty_ramp);
    maybe_mutate(rng, &mut params.vib_strength);
    maybe_mutate(rng, &mut params.vib_speed);
    maybe_mutate(rng, &mut params.vib_delay);
    maybe_mutate(rng, &mut params.env_attack);
    maybe_mutate(rng, &mut params.env_sustain);
    maybe_mutate(rng, &mut params.env_decay);
    maybe_mutate(rng, &mut params.env_punch);
    maybe_mutate(rng, &mut params.lpf_resonance);
    maybe_mutate(rng, &mut params.lpf_freq);
    maybe_mutate(rng, &mut params.lpf_ramp);
    maybe_mutate(rng, &mut params.hpf_freq);
    maybe_mutate(rng, &mut params.hpf_ramp);
    maybe_mutate(rng, &mut params.pha_offset);
    maybe_mutate(rng, &mut params.pha_ramp);
    maybe_mutate(rng, &mut params.repeat_speed);
    maybe_mutate(rng, &mut params.arp_speed);
    maybe_mutate(rng, &mut params.arp_mod);
}

/// 50% chance to nudge `value` by up to +/-0.05.
fn maybe_mutate<R: Rng + ?Sized>(rng: &mut R, value: &mut f32) {
    if rnd(rng, 1) != 0 {
        *value += frnd(rng, 0.1) - 0.05;
    }
}

/// A uniformly distributed float in `0.0..=range`, quantized to 1/10000 steps
/// like sfxr's original `frnd`.
fn frnd<R: Rng + ?Sized>(rng: &mut R, range: f32) -> f32 {
    (rng.gen_range(0..=10_000) as f32 / 10_000.0) * range
}

/// A uniformly distributed integer in `0..=max_inclusive`.
fn rnd<R: Rng + ?Sized>(rng: &mut R, max_inclusive: u32) -> u32 {
    rng.gen_range(0..=max_inclusive)
}

/// Maps a 0-3 index to a waveform, matching sfxr's `rnd(2)`/`rnd(3)` calls.
fn wave_from_index(index: u32) -> Waveform {
    match index {
        0 => Waveform::Square,
        1 => Waveform::Sawtooth,
        2 => Waveform::Sine,
        _ => Waveform::Noise,
    }
}

/// Turns on `filter_on` whenever a preset/randomization set a non-default
/// filter parameter, so the UI's filter checkbox reflects the sound.
fn enable_filters_when_configured(params: &mut SoundParams) {
    params.filter_on = params.lpf_freq != 1.0
        || params.lpf_ramp != 0.0
        || params.lpf_resonance != 0.0
        || params.hpf_freq != 0.0
        || params.hpf_ramp != 0.0;
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng, rngs::StdRng};

    use super::{PresetCategory, generate, mutate, randomize_in_place};
    use crate::params::{SoundParams, Waveform};

    #[test]
    fn reference_presets_stay_within_expected_bounds() {
        for (index, category) in PresetCategory::ALL.into_iter().enumerate() {
            let mut rng = StdRng::seed_from_u64(index as u64 + 1);
            let params = generate(category, &mut rng);
            assert!(params.sound_vol == 1.0);
            assert!(params.base_freq.is_finite());
            assert!((0.0..=1.0).contains(&params.base_freq));
            assert!((-1.0..=1.0).contains(&params.freq_ramp));
            assert!((-1.0..=1.0).contains(&params.freq_dramp));
            assert!((0.0..=1.0).contains(&params.freq_limit));
            assert!((0.0..=1.0).contains(&params.env_attack));
            assert!((0.0..=1.0).contains(&params.env_sustain));
            assert!((0.0..=1.0).contains(&params.env_decay));
            assert!((0.0..=0.8).contains(&params.env_punch));
            assert!((0.0..=1.0).contains(&params.lpf_freq));
            assert!((0.0..=1.0).contains(&params.hpf_freq));
            assert!((-1.0..=1.0).contains(&params.arp_mod));
            match category {
                PresetCategory::Explosion => assert_eq!(params.waveform, Waveform::Noise),
                PresetCategory::Jump => assert_eq!(params.waveform, Waveform::Square),
                _ => {}
            }
        }
    }

    #[test]
    fn seeded_randomize_preserves_waveform_and_matches_original_ranges() {
        let mut rng = StdRng::seed_from_u64(99);
        let mut params = SoundParams {
            waveform: Waveform::Noise,
            ..SoundParams::default()
        };

        randomize_in_place(&mut params, &mut rng);

        assert_eq!(params.waveform, Waveform::Noise);
        assert!((-0.5..=1.5).contains(&params.base_freq));
        assert_eq!(params.freq_limit, 0.0);
        assert!((-1.0..=1.0).contains(&params.freq_ramp));
        assert!((-1.0..=1.0).contains(&params.freq_dramp));
        assert!((-1.0..=1.0).contains(&params.duty));
        assert!((-1.0..=1.0).contains(&params.duty_ramp));
        assert!((-1.0..=1.0).contains(&params.vib_strength));
        assert!((-1.0..=1.0).contains(&params.vib_speed));
        assert!((-1.0..=1.0).contains(&params.vib_delay));
        assert!((-1.0..=1.0).contains(&params.env_attack));
        assert!((0.0..=1.0).contains(&params.env_sustain));
        assert!((-1.0..=1.5).contains(&params.env_decay));
        assert!((0.0..=0.64).contains(&params.env_punch));
        assert!((-1.0..=1.0).contains(&params.lpf_resonance));
        assert!((0.0..=1.0).contains(&params.lpf_freq));
        assert!((-1.0..=1.0).contains(&params.lpf_ramp));
        assert!((0.0..=1.0).contains(&params.hpf_freq));
        assert!((-1.0..=1.0).contains(&params.hpf_ramp));
        assert!((-1.0..=1.0).contains(&params.pha_offset));
        assert!((-1.0..=1.0).contains(&params.pha_ramp));
        assert!((-1.0..=1.0).contains(&params.repeat_speed));
        assert!((-1.0..=1.0).contains(&params.arp_speed));
        assert!((-1.0..=1.0).contains(&params.arp_mod));
    }

    #[test]
    fn seeded_mutate_changes_parameters_without_nan() {
        let mut rng = StdRng::seed_from_u64(7);
        let params = SoundParams::default();
        let mutated = mutate(params, &mut rng);

        assert_ne!(mutated, params);
        assert!(mutated.base_freq.is_finite());
        assert!(mutated.env_decay.is_finite());
        assert!(mutated.arp_mod.is_finite());
    }
}
