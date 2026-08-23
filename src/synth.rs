//! The core sound engine: turns [`SoundParams`] into PCM samples.
//!
//! This is a fairly direct port of sfxr's `SynthSample`, preserving its
//! stateful, frame-at-a-time rendering (oscillator, envelope, vibrato,
//! low/high-pass filter, and phaser) instead of restructuring it into a
//! more idiomatic pipeline, so the sound stays faithful to the original.

use crate::params::{SoundParams, Waveform};

const MASTER_VOLUME: f32 = 0.05;
const TWO_PI: f32 = core::f32::consts::TAU;

/// Stateful, per-sound synthesizer. Create one with [`Synthesizer::new`] and
/// pull samples with [`Synthesizer::render_frames`] until
/// [`Synthesizer::is_finished`] returns `true`.
#[derive(Debug, Clone)]
pub struct Synthesizer {
    params: SoundParams,
    playing_sample: bool,
    phase: i32,
    fperiod: f64,
    fmaxperiod: f64,
    fslide: f64,
    fdslide: f64,
    period: i32,
    square_duty: f32,
    square_slide: f32,
    env_stage: usize,
    env_time: i32,
    env_length: [i32; 3],
    env_vol: f32,
    fphase: f32,
    fdphase: f32,
    iphase: i32,
    phaser_buffer: [f32; 1024],
    ipp: usize,
    noise_buffer: [f32; 32],
    fltp: f32,
    fltdp: f32,
    fltw: f32,
    fltw_d: f32,
    fltdmp: f32,
    fltphp: f32,
    flthp: f32,
    flthp_d: f32,
    vib_phase: f32,
    vib_speed: f32,
    vib_amp: f32,
    rep_time: i32,
    rep_limit: i32,
    arp_time: i32,
    arp_limit: i32,
    arp_mod: f64,
    noise_seed: u64,
    noise_state: u64,
}

impl Synthesizer {
    /// Creates a synthesizer for `params`, ready to render from the start of
    /// the sound.
    pub fn new(params: SoundParams) -> Self {
        let noise_seed = noise_seed(&params);
        let mut synth = Self {
            params,
            playing_sample: true,
            phase: 0,
            fperiod: 0.0,
            fmaxperiod: 0.0,
            fslide: 0.0,
            fdslide: 0.0,
            period: 0,
            square_duty: 0.0,
            square_slide: 0.0,
            env_stage: 0,
            env_time: 0,
            env_length: [0; 3],
            env_vol: 0.0,
            fphase: 0.0,
            fdphase: 0.0,
            iphase: 0,
            phaser_buffer: [0.0; 1024],
            ipp: 0,
            noise_buffer: [0.0; 32],
            fltp: 0.0,
            fltdp: 0.0,
            fltw: 0.0,
            fltw_d: 0.0,
            fltdmp: 0.0,
            fltphp: 0.0,
            flthp: 0.0,
            flthp_d: 0.0,
            vib_phase: 0.0,
            vib_speed: 0.0,
            vib_amp: 0.0,
            rep_time: 0,
            rep_limit: 0,
            arp_time: 0,
            arp_limit: 0,
            arp_mod: 0.0,
            noise_seed,
            noise_state: noise_seed,
        };
        synth.reset();
        synth
    }

    /// Returns the parameters this synthesizer was created with.
    pub fn params(&self) -> SoundParams {
        self.params
    }

    /// Restarts the sound from the beginning, re-seeding the noise generator
    /// so repeated plays sound identical.
    pub fn reset(&mut self) {
        self.noise_state = self.noise_seed;
        self.reset_sample(false);
    }

    /// Restarts the sound for the "repeat speed" feature: resets envelope
    /// and pitch state but keeps the noise generator running.
    pub fn restart(&mut self) {
        self.reset_sample(true);
    }

    /// Returns `true` once the sound's envelope has fully decayed.
    pub fn is_finished(&self) -> bool {
        !self.playing_sample
    }

    /// Renders one frame per element of `buffer`. Once the sound finishes,
    /// remaining frames (and all later calls until [`Synthesizer::reset`])
    /// are filled with silence.
    pub fn render_frames(&mut self, buffer: &mut [f32]) {
        for (index, frame) in buffer.iter_mut().enumerate() {
            if !self.playing_sample {
                *frame = 0.0;
                buffer[index + 1..].fill(0.0);
                break;
            }

            self.rep_time += 1;
            if self.rep_limit != 0 && self.rep_time >= self.rep_limit {
                self.rep_time = 0;
                self.reset_sample(true);
            }

            self.arp_time += 1;
            if self.arp_limit != 0 && self.arp_time >= self.arp_limit {
                self.arp_limit = 0;
                self.fperiod *= self.arp_mod;
            }
            self.fslide += self.fdslide;
            self.fperiod *= self.fslide;
            if self.fperiod > self.fmaxperiod {
                self.fperiod = self.fmaxperiod;
                if self.params.freq_limit > 0.0 {
                    self.playing_sample = false;
                }
            }

            let mut rfperiod = self.fperiod;
            if self.vib_amp > 0.0 {
                self.vib_phase += self.vib_speed;
                rfperiod = self.fperiod * (1.0 + f64::from(self.vib_phase.sin() * self.vib_amp));
            }

            self.period = rfperiod as i32;
            if self.period < 8 {
                self.period = 8;
            }

            self.square_duty += self.square_slide;
            self.square_duty = self.square_duty.clamp(0.0, 0.5);

            self.env_time += 1;
            if self.env_time > self.env_length[self.env_stage] {
                self.env_time = 0;
                self.env_stage += 1;
                if self.env_stage == 3 {
                    self.playing_sample = false;
                }
            }

            if self.env_stage == 0 {
                self.env_vol = self.env_time as f32 / self.env_length[0] as f32;
            } else if self.env_stage == 1 {
                self.env_vol = 1.0
                    + (1.0 - self.env_time as f32 / self.env_length[1] as f32).powf(1.0)
                        * 2.0
                        * self.params.env_punch;
            } else if self.env_stage == 2 {
                self.env_vol = 1.0 - self.env_time as f32 / self.env_length[2] as f32;
            }

            self.fphase += self.fdphase;
            self.iphase = (self.fphase as i32).abs().min(1023);

            if self.params.filter_on && self.flthp_d != 0.0 {
                self.flthp *= self.flthp_d;
                self.flthp = self.flthp.clamp(0.00001, 0.1);
            }

            let mut supersample = 0.0;
            for _ in 0..8 {
                self.phase += 1;
                if self.phase >= self.period {
                    self.phase %= self.period;
                    if self.params.waveform == Waveform::Noise {
                        self.refill_noise_buffer();
                    }
                }

                let fp = self.phase as f32 / self.period as f32;
                let mut sample = match self.params.waveform {
                    Waveform::Square => {
                        if fp < self.square_duty {
                            0.5
                        } else {
                            -0.5
                        }
                    }
                    Waveform::Sawtooth => 1.0 - fp * 2.0,
                    Waveform::Sine => (fp * TWO_PI).sin(),
                    Waveform::Noise => self.noise_buffer[(self.phase * 32 / self.period) as usize],
                };

                if self.params.filter_on {
                    let previous = self.fltp;
                    self.fltw *= self.fltw_d;
                    self.fltw = self.fltw.clamp(0.0, 0.1);
                    if self.params.lpf_freq != 1.0 {
                        self.fltdp += (sample - self.fltp) * self.fltw;
                        self.fltdp -= self.fltdp * self.fltdmp;
                    } else {
                        self.fltp = sample;
                        self.fltdp = 0.0;
                    }
                    self.fltp += self.fltdp;

                    self.fltphp += self.fltp - previous;
                    self.fltphp -= self.fltphp * self.flthp;
                    sample = self.fltphp;
                } else {
                    self.fltp = sample;
                }

                self.phaser_buffer[self.ipp & 1023] = sample;
                sample +=
                    self.phaser_buffer[((self.ipp as i32 - self.iphase + 1024) & 1023) as usize];
                self.ipp = (self.ipp + 1) & 1023;

                supersample += sample * self.env_vol;
            }

            let sample =
                (supersample / 8.0 * MASTER_VOLUME * 2.0 * self.params.sound_vol).clamp(-1.0, 1.0);
            *frame = sample;
        }
    }

    fn reset_sample(&mut self, restart: bool) {
        if !restart {
            self.phase = 0;
        }

        self.fperiod = 100.0 / f64::from(self.params.base_freq * self.params.base_freq + 0.001);
        self.period = self.fperiod as i32;
        self.fmaxperiod =
            100.0 / f64::from(self.params.freq_limit * self.params.freq_limit + 0.001);
        self.fslide = 1.0 - f64::from(self.params.freq_ramp).powi(3) * 0.01;
        self.fdslide = -f64::from(self.params.freq_dramp).powi(3) * 0.000001;
        self.square_duty = 0.5 - self.params.duty * 0.5;
        self.square_slide = -self.params.duty_ramp * 0.00005;
        self.arp_mod = if self.params.arp_mod >= 0.0 {
            1.0 - f64::from(self.params.arp_mod).powi(2) * 0.9
        } else {
            1.0 + f64::from(self.params.arp_mod).powi(2) * 10.0
        };
        self.arp_time = 0;
        self.arp_limit = ((1.0 - self.params.arp_speed).powi(2) * 20_000.0 + 32.0) as i32;
        if self.params.arp_speed == 1.0 {
            self.arp_limit = 0;
        }
        self.playing_sample = true;

        if restart {
            return;
        }

        self.fltp = 0.0;
        self.fltdp = 0.0;
        self.fltw = self.params.lpf_freq.powi(3) * 0.1;
        self.fltw_d = 1.0 + self.params.lpf_ramp * 0.0001;
        self.fltdmp = 5.0 / (1.0 + self.params.lpf_resonance.powi(2) * 20.0) * (0.01 + self.fltw);
        if self.fltdmp > 0.8 {
            self.fltdmp = 0.8;
        }
        self.fltphp = 0.0;
        self.flthp = self.params.hpf_freq.powi(2) * 0.1;
        self.flthp_d = 1.0 + self.params.hpf_ramp * 0.0003;

        self.vib_phase = 0.0;
        self.vib_speed = self.params.vib_speed.powi(2) * 0.01;
        self.vib_amp = self.params.vib_strength * 0.5;

        self.env_vol = 0.0;
        self.env_stage = 0;
        self.env_time = 0;
        self.env_length[0] = (self.params.env_attack * self.params.env_attack * 100_000.0) as i32;
        self.env_length[1] = (self.params.env_sustain * self.params.env_sustain * 100_000.0) as i32;
        self.env_length[2] = (self.params.env_decay * self.params.env_decay * 100_000.0) as i32;

        self.fphase = self.params.pha_offset.powi(2) * 1020.0;
        if self.params.pha_offset < 0.0 {
            self.fphase = -self.fphase;
        }
        self.fdphase = self.params.pha_ramp.powi(2);
        if self.params.pha_ramp < 0.0 {
            self.fdphase = -self.fdphase;
        }
        self.iphase = (self.fphase as i32).abs();
        self.ipp = 0;
        self.phaser_buffer.fill(0.0);

        self.refill_noise_buffer();

        self.rep_time = 0;
        self.rep_limit = ((1.0 - self.params.repeat_speed).powi(2) * 20_000.0 + 32.0) as i32;
        if self.params.repeat_speed == 0.0 {
            self.rep_limit = 0;
        }
    }

    fn refill_noise_buffer(&mut self) {
        for index in 0..self.noise_buffer.len() {
            self.noise_buffer[index] = self.next_noise_sample();
        }
    }

    fn next_noise_sample(&mut self) -> f32 {
        let mut state = self.noise_state;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        self.noise_state = state;
        let value = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let unit = ((value >> 40) as u32) as f32 / (1u32 << 24) as f32;
        unit * 2.0 - 1.0
    }
}

/// Derives a deterministic xorshift seed from `params` so identical
/// parameters always produce identical noise (and thus identical audio).
fn noise_seed(params: &SoundParams) -> u64 {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let values = [
        params.sound_vol.to_bits(),
        params.base_freq.to_bits(),
        params.freq_limit.to_bits(),
        params.freq_ramp.to_bits(),
        params.freq_dramp.to_bits(),
        params.duty.to_bits(),
        params.duty_ramp.to_bits(),
        params.vib_strength.to_bits(),
        params.vib_speed.to_bits(),
        params.vib_delay.to_bits(),
        params.env_attack.to_bits(),
        params.env_sustain.to_bits(),
        params.env_decay.to_bits(),
        params.env_punch.to_bits(),
        params.lpf_resonance.to_bits(),
        params.lpf_freq.to_bits(),
        params.lpf_ramp.to_bits(),
        params.hpf_freq.to_bits(),
        params.hpf_ramp.to_bits(),
        params.pha_offset.to_bits(),
        params.pha_ramp.to_bits(),
        params.repeat_speed.to_bits(),
        params.arp_speed.to_bits(),
        params.arp_mod.to_bits(),
    ];

    seed ^= match params.waveform {
        Waveform::Square => 0,
        Waveform::Sawtooth => 1,
        Waveform::Sine => 2,
        Waveform::Noise => 3,
    };
    if params.filter_on {
        seed ^= 0x517C_C1B7_2722_0A95;
    }

    for value in values {
        seed ^= u64::from(value)
            .wrapping_add(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(seed << 6)
            .wrapping_add(seed >> 2);
    }

    if seed == 0 { 1 } else { seed }
}

#[cfg(test)]
mod tests {
    use super::Synthesizer;
    use crate::params::{SoundParams, Waveform};

    #[test]
    fn render_frames_stays_finite_and_finishes() {
        let params = SoundParams {
            waveform: Waveform::Square,
            base_freq: 0.45,
            env_attack: 0.0,
            env_sustain: 0.01,
            env_decay: 0.01,
            ..SoundParams::default()
        };
        let mut synth = Synthesizer::new(params);

        let mut rendered = 0;
        let mut buffer = [0.0; 64];
        while !synth.is_finished() && rendered < 4_096 {
            synth.render_frames(&mut buffer);
            assert!(buffer.iter().all(|sample| sample.is_finite()));
            rendered += buffer.len();
        }

        assert!(synth.is_finished(), "synth never reached completion");

        let mut tail = [1.0; 16];
        synth.render_frames(&mut tail);
        assert_eq!(tail, [0.0; 16]);
    }

    #[test]
    fn reset_restarts_finished_sounds() {
        let params = SoundParams {
            env_attack: 0.0,
            env_sustain: 0.01,
            env_decay: 0.01,
            ..SoundParams::default()
        };
        let mut synth = Synthesizer::new(params);
        let mut buffer = [0.0; 128];

        for _ in 0..32 {
            synth.render_frames(&mut buffer);
            if synth.is_finished() {
                break;
            }
        }
        assert!(synth.is_finished());

        synth.reset();
        assert!(!synth.is_finished());
        let mut replay = [0.0; 32];
        synth.render_frames(&mut replay);
        assert!(replay.iter().any(|sample| *sample != 0.0));
    }

    #[test]
    fn filter_switch_controls_filter_processing() {
        let unfiltered = SoundParams {
            waveform: Waveform::Sawtooth,
            filter_on: false,
            lpf_freq: 0.1,
            hpf_freq: 0.5,
            ..SoundParams::default()
        };
        let filtered = SoundParams {
            filter_on: true,
            ..unfiltered
        };
        let mut unfiltered_synth = Synthesizer::new(unfiltered);
        let mut filtered_synth = Synthesizer::new(filtered);
        let mut unfiltered_samples = [0.0; 128];
        let mut filtered_samples = [0.0; 128];

        unfiltered_synth.render_frames(&mut unfiltered_samples);
        filtered_synth.render_frames(&mut filtered_samples);

        assert_ne!(unfiltered_samples, filtered_samples);
    }
}
