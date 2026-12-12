use std::f64::consts::PI;

use crate::types::{EqMode, EqualizerSettings, PeqFilterType};

pub const EQ_FREQUENCIES: [f64; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

fn design_biquad(
    sample_rate: f64,
    filter_type: PeqFilterType,
    freq: f64,
    q: f64,
    gain_db: f64,
) -> BiquadCoeffs {
    let freq = freq.clamp(10.0, sample_rate * 0.48);
    let q = q.clamp(0.1, 20.0);
    let w0 = 2.0 * PI * freq / sample_rate;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);
    let a = 10.0_f64.powf(gain_db / 40.0);

    let (b0, b1, b2, a0, a1, a2) = match filter_type {
        PeqFilterType::Peaking => {
            if gain_db.abs() < 0.01 {
                return BiquadCoeffs::default();
            }
            (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            )
        }
        PeqFilterType::LowShelf => {
            if gain_db.abs() < 0.01 {
                return BiquadCoeffs::default();
            }
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
        PeqFilterType::HighShelf => {
            if gain_db.abs() < 0.01 {
                return BiquadCoeffs::default();
            }
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
        PeqFilterType::LowPass => (
            (1.0 - cos_w0) / 2.0,
            1.0 - cos_w0,
            (1.0 - cos_w0) / 2.0,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        PeqFilterType::HighPass => (
            (1.0 + cos_w0) / 2.0,
            -(1.0 + cos_w0),
            (1.0 + cos_w0) / 2.0,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
    };

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

pub struct DspProcessor {
    sample_rate: u32,
    channels: usize,
    eq: EqualizerSettings,
    replay_gain_db: f32,
    volume: f32,
    muted: bool,
    active_coeffs: Vec<BiquadCoeffs>,
    states: Vec<Vec<BiquadState>>,
}

impl DspProcessor {
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let mut proc = Self {
            sample_rate,
            channels: channels.max(1),
            eq: EqualizerSettings::default(),
            replay_gain_db: 0.0,
            volume: 1.0,
            muted: false,
            active_coeffs: Vec::new(),
            states: vec![Vec::new(); channels.max(1)],
        };
        proc.recompute_coeffs();
        proc
    }

    pub fn configure_stream(&mut self, sample_rate: u32, channels: usize) {
        let ch = channels.max(1);
        if self.sample_rate != sample_rate || self.channels != ch {
            self.sample_rate = sample_rate;
            self.channels = ch;
            self.recompute_coeffs();
        }
    }

    pub fn set_eq(&mut self, eq: EqualizerSettings) {
        self.eq = eq;
        self.recompute_coeffs();
    }

    pub fn set_replay_gain_db(&mut self, db: f32) {
        self.replay_gain_db = db;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn reset_states(&mut self) {
        for ch_states in &mut self.states {
            for st in ch_states.iter_mut() {
                *st = BiquadState::default();
            }
        }
    }

    fn eq_is_active(&self) -> bool {
        self.eq.enabled && self.eq.mode != EqMode::Off
    }

    /// Returns true when no DSP, no ReplayGain, and unity volume (1.0, unmuted) are active.
    pub fn is_bypassed(&self) -> bool {
        !self.eq_is_active()
            && self.replay_gain_db.abs() < 0.001
            && !self.muted
            && self.volume >= 0.9999
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.sample_rate.max(8000) as f64;
        self.active_coeffs.clear();

        if self.eq_is_active() {
            match self.eq.mode {
                EqMode::Off => {}
                EqMode::Graphic => {
                    for (i, &freq) in EQ_FREQUENCIES.iter().enumerate() {
                        let gain = self.eq.bands.get(i).copied().unwrap_or(0.0) as f64;
                        self.active_coeffs.push(design_biquad(
                            sr,
                            PeqFilterType::Peaking,
                            freq,
                            1.41,
                            gain,
                        ));
                    }
                }
                EqMode::Parametric => {
                    for band in self.eq.peq_bands.iter().take(16) {
                        if band.enabled {
                            self.active_coeffs.push(design_biquad(
                                sr,
                                band.filter_type,
                                band.frequency as f64,
                                band.q as f64,
                                band.gain_db as f64,
                            ));
                        }
                    }
                }
            }
        }

        let num_bands = self.active_coeffs.len();
        if self.states.len() != self.channels
            || self.states.first().map(|v| v.len()).unwrap_or(0) != num_bands
        {
            self.states = vec![vec![BiquadState::default(); num_bands]; self.channels];
        }
    }

    /// Process interleaved `f32` samples in-place.
    pub fn process_interleaved_f32(&mut self, samples: &mut [f32]) {
        if self.is_bypassed() {
            return;
        }
        if self.muted || self.volume <= 0.0001 {
            samples.fill(0.0);
            return;
        }

        let vol_gain = if self.volume >= 0.9999 {
            1.0_f64
        } else {
            (self.volume as f64).powi(3)
        };

        let rg_gain = if self.replay_gain_db.abs() >= 0.001 {
            10.0_f64.powf(self.replay_gain_db as f64 / 20.0)
        } else {
            1.0
        };

        let eq_active = self.eq_is_active();
        let preamp_gain = if eq_active && self.eq.preamp_db.abs() >= 0.001 {
            10.0_f64.powf(self.eq.preamp_db as f64 / 20.0)
        } else {
            1.0
        };

        let total_gain = vol_gain * rg_gain * preamp_gain;
        let ch_count = self.channels;

        for frame in samples.chunks_exact_mut(ch_count) {
            for (ch, sample) in frame.iter_mut().enumerate() {
                let mut x = (*sample as f64) * total_gain;
                if eq_active {
                    let st = &mut self.states[ch];
                    for (band, c) in self.active_coeffs.iter().enumerate() {
                        x = st[band].process(x, c);
                    }
                }
                *sample = x.clamp(-1.0, 1.0) as f32;
            }
        }
    }
}
