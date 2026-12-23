//! Automix / Crossfade Transition Engine:
//! - 24 dB/oct 2-stage Butterworth & Linkwitz-Riley (LR4) SVF low/high-pass transition filter
//!   with geometric 64-frame cutoff gliding and clean parked-state integrator reset.
//! - Equal-power, harmonic S-curve, linear, and DJ crossfade gain curves.

use core::f64::consts::{FRAC_PI_2, PI};

/// Parked low-pass cutoff frequency (transparent bypass above ~19.9 kHz).
pub const TRANSITION_OPEN_HZ: f32 = 20_000.0;
/// Parked high-pass cutoff frequency (transparent bypass below ~20.5 Hz).
pub const TRANSITION_OFF_HZ: f32 = 20.0;

const GLIDE_FRAMES: usize = 64;
const GLIDE_RATE: f64 = 0.05;
const DENORMAL_FLOOR: f64 = 1e-12;
const MAX_CHANNELS: usize = 8;

/// Exact 4th-order Butterworth (24 dB/oct) stage Qs: `1/(2 cos(π/8))` and `1/(2 cos(3π/8))`.
const BUTTERWORTH_4TH_Q: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_6];

/// Exact 4th-order Linkwitz-Riley (LR4, 24 dB/oct) stage Qs: two cascaded 2nd-order Butterworths.
const LINKWITZ_RILEY_4TH_Q: [f64; 2] = [
    core::f64::consts::FRAC_1_SQRT_2,
    core::f64::consts::FRAC_1_SQRT_2,
];

/// Crossfade gain curve profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum CrossfadeCurve {
    /// Constant-power cosine/sine curve: `out^2 + in^2 = 1.0`.
    EqualPower,
    /// Smooth S-curve harmonic constant-power blend (gentle attack & tail slopes).
    Harmonic,
    /// Straight linear ramp `(1 - t, t)`.
    Linear,
    /// DJ overlap curve (keeps both decks hot through the middle before tapering).
    DjOverlap,
}

impl CrossfadeCurve {
    /// Parses a curve name string (`"equal_power"`, `"harmonic"`, `"linear"`, `"dj_overlap"`).
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "harmonic" | "smooth" | "s_curve" => Self::Harmonic,
            "linear" => Self::Linear,
            "dj" | "dj_overlap" | "club" => Self::DjOverlap,
            _ => Self::EqualPower,
        }
    }
}

/// 24 dB/oct transition filter alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionFilterKind {
    /// 4th-order maximally-flat Butterworth (`Q = [0.54120, 1.30656]`).
    Butterworth24,
    /// 4th-order Linkwitz-Riley (`Q = [0.70711, 0.70711]`, phase-aligned LP + HP sum).
    LinkwitzRiley24,
}

/// Computes equal-power crossfade gains `(gain_out, gain_in)` for `t` in `[0.0, 1.0]`.
#[inline]
pub fn equal_power_gains(t: f32) -> (f32, f32) {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0) as f64
    } else {
        0.0
    };
    let angle = t * FRAC_PI_2;
    (angle.cos() as f32, angle.sin() as f32)
}

/// Computes `(gain_out, gain_in)` for progress `t` in `[0.0, 1.0]` using the chosen curve.
pub fn compute_crossfade_gains(t: f32, curve: CrossfadeCurve) -> (f32, f32) {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0) as f64
    } else {
        0.0
    };
    match curve {
        CrossfadeCurve::EqualPower => {
            let a = t * FRAC_PI_2;
            (a.cos() as f32, a.sin() as f32)
        }
        CrossfadeCurve::Harmonic => {
            // Smoothstep cosine warp into constant-power arc
            let s = 0.5 - 0.5 * (t * PI).cos();
            let a = s * FRAC_PI_2;
            (a.cos() as f32, a.sin() as f32)
        }
        CrossfadeCurve::Linear => ((1.0 - t) as f32, t as f32),
        CrossfadeCurve::DjOverlap => {
            // Incoming ramps in over 0..0.45, outgoing holds until 0.55 then exits cleanly
            let g_in = ((t / 0.45).clamp(0.0, 1.0) * FRAC_PI_2).sin();
            let g_out = (((t - 0.55) / 0.45).clamp(0.0, 1.0) * FRAC_PI_2).cos();
            (g_out as f32, g_in as f32)
        }
    }
}

/// Computes DJ-style bass-swap filter cutoffs `(out_low_hz, out_high_hz, in_low_hz, in_high_hz)`
/// for transition progress `t` in `[0.0, 1.0]`.
pub fn compute_crossfade_filter_cutoffs(t: f32) -> (f32, f32, f32, f32) {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Incoming deck starts high-passed at 260 Hz (bass muted), then opens down to 20 Hz by t = 0.6
    let in_bass_open = (t / 0.6).clamp(0.0, 1.0);
    let in_high_hz = (260.0_f32.ln() + (TRANSITION_OFF_HZ.ln() - 260.0_f32.ln()) * in_bass_open).exp();

    // Outgoing deck swaps bass out from 20 Hz up to 280 Hz between t = 0.35..0.85,
    // and gently rolls off highs from 20 kHz down to 2.5 kHz in the tail.
    let out_bass_cut = ((t - 0.35) / 0.5).clamp(0.0, 1.0);
    let out_high_hz =
        (TRANSITION_OFF_HZ.ln() + (280.0_f32.ln() - TRANSITION_OFF_HZ.ln()) * out_bass_cut).exp();
    let out_air_cut = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
    let out_low_hz =
        (TRANSITION_OPEN_HZ.ln() + (2500.0_f32.ln() - TRANSITION_OPEN_HZ.ln()) * out_air_cut).exp();

    (out_low_hz, out_high_hz, TRANSITION_OPEN_HZ, in_high_hz)
}

#[derive(Debug, Clone, Copy)]
struct StageCoeffs {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl StageCoeffs {
    fn compute(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let fc = freq_hz.clamp(10.0, 0.45 * sample_rate);
        let g = (PI * fc / sample_rate).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { k, a1, a2, a3 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct StageState {
    ic1: f64,
    ic2: f64,
}

impl StageState {
    #[inline]
    fn process_lp(&mut self, x: f64, c: &StageCoeffs) -> f64 {
        let v3 = x - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }

    #[inline]
    fn process_hp(&mut self, x: f64, c: &StageCoeffs) -> f64 {
        let v3 = x - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        x - c.k * v1 - v2
    }

    #[inline]
    fn flush_denormals(&mut self) {
        if !self.ic1.is_finite() || self.ic1.abs() < DENORMAL_FLOOR {
            self.ic1 = 0.0;
        }
        if !self.ic2.is_finite() || self.ic2.abs() < DENORMAL_FLOOR {
            self.ic2 = 0.0;
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// 24 dB/oct 2-stage SVF low-pass & high-pass transition filter for smooth DJ-style sweeps.
pub struct TransitionFilter {
    sample_rate: f64,
    channels: usize,
    stage_qs: [f64; 2],

    cur_low_hz: f64,
    cur_high_hz: f64,
    lp_coeffs: [StageCoeffs; 2],
    hp_coeffs: [StageCoeffs; 2],
    lp_states: [[StageState; MAX_CHANNELS]; 2],
    hp_states: [[StageState; MAX_CHANNELS]; 2],
    frames_since_glide: usize,
}

impl TransitionFilter {
    /// Creates a 24 dB/oct Butterworth SVF transition filter parked open (transparent).
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self::with_kind(sample_rate, channels, TransitionFilterKind::Butterworth24)
    }

    /// Creates a 24 dB/oct transition filter with the specified alignment
    /// (Butterworth or Linkwitz-Riley LR4).
    pub fn with_kind(sample_rate: f32, channels: usize, kind: TransitionFilterKind) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            (sample_rate as f64).clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let ch = channels.clamp(1, MAX_CHANNELS);
        let stage_qs = match kind {
            TransitionFilterKind::Butterworth24 => BUTTERWORTH_4TH_Q,
            TransitionFilterKind::LinkwitzRiley24 => LINKWITZ_RILEY_4TH_Q,
        };
        let open = TRANSITION_OPEN_HZ as f64;
        let off = TRANSITION_OFF_HZ as f64;

        let lp_coeffs = [
            StageCoeffs::compute(open, stage_qs[0], sr),
            StageCoeffs::compute(open, stage_qs[1], sr),
        ];
        let hp_coeffs = [
            StageCoeffs::compute(off, stage_qs[0], sr),
            StageCoeffs::compute(off, stage_qs[1], sr),
        ];

        Self {
            sample_rate: sr,
            channels: ch,
            stage_qs,
            cur_low_hz: open,
            cur_high_hz: off,
            lp_coeffs,
            hp_coeffs,
            lp_states: [[StageState::default(); MAX_CHANNELS]; 2],
            hp_states: [[StageState::default(); MAX_CHANNELS]; 2],
            frames_since_glide: 0,
        }
    }

    #[inline]
    fn sanitize_cutoff(hz: f32, default: f32) -> f64 {
        if hz.is_finite() {
            (hz as f64).clamp(TRANSITION_OFF_HZ as f64, TRANSITION_OPEN_HZ as f64)
        } else {
            default as f64
        }
    }

    /// Clears all filter integrators and snaps cutoffs immediately to `(low_hz, high_hz)`.
    pub fn flush(&mut self, low_hz: f32, high_hz: f32) {
        for stage in &mut self.lp_states {
            for ch in stage {
                ch.clear();
            }
        }
        for stage in &mut self.hp_states {
            for ch in stage {
                ch.clear();
            }
        }
        self.cur_low_hz = Self::sanitize_cutoff(low_hz, TRANSITION_OPEN_HZ);
        self.cur_high_hz = Self::sanitize_cutoff(high_hz, TRANSITION_OFF_HZ);
        self.rebuild_lp();
        self.rebuild_hp();
        self.frames_since_glide = 0;
    }

    fn rebuild_lp(&mut self) {
        self.lp_coeffs[0] =
            StageCoeffs::compute(self.cur_low_hz, self.stage_qs[0], self.sample_rate);
        self.lp_coeffs[1] =
            StageCoeffs::compute(self.cur_low_hz, self.stage_qs[1], self.sample_rate);
    }

    fn rebuild_hp(&mut self) {
        self.hp_coeffs[0] =
            StageCoeffs::compute(self.cur_high_hz, self.stage_qs[0], self.sample_rate);
        self.hp_coeffs[1] =
            StageCoeffs::compute(self.cur_high_hz, self.stage_qs[1], self.sample_rate);
    }

    #[inline]
    fn lp_parked(&self, target_low: f64) -> bool {
        self.cur_low_hz >= (TRANSITION_OPEN_HZ as f64 - 1.0)
            && target_low >= (TRANSITION_OPEN_HZ as f64 - 1.0)
    }

    #[inline]
    fn hp_parked(&self, target_high: f64) -> bool {
        self.cur_high_hz <= (TRANSITION_OFF_HZ as f64 + 0.5)
            && target_high <= (TRANSITION_OFF_HZ as f64 + 0.5)
    }

    fn step_glide(&mut self, target_low: f64, target_high: f64) {
        if (target_low / self.cur_low_hz - 1.0).abs() > 1e-6 {
            let next =
                (self.cur_low_hz.ln() + (target_low.ln() - self.cur_low_hz.ln()) * GLIDE_RATE)
                    .exp();
            self.cur_low_hz = if (target_low / next - 1.0).abs() < 0.002 {
                target_low
            } else {
                next
            };
            self.rebuild_lp();
        }
        if self.lp_parked(target_low) {
            for stage in &mut self.lp_states {
                for ch in stage {
                    ch.clear();
                }
            }
        }

        if (target_high / self.cur_high_hz - 1.0).abs() > 1e-6 {
            let next =
                (self.cur_high_hz.ln() + (target_high.ln() - self.cur_high_hz.ln()) * GLIDE_RATE)
                    .exp();
            self.cur_high_hz = if (target_high / next - 1.0).abs() < 0.002 {
                target_high
            } else {
                next
            };
            self.rebuild_hp();
        }
        if self.hp_parked(target_high) {
            for stage in &mut self.hp_states {
                for ch in stage {
                    ch.clear();
                }
            }
        }
    }

    /// Processes planar stereo slices in place with smoothly gliding low-pass & high-pass cutoffs.
    pub fn process_planar_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        low_hz: f32,
        high_hz: f32,
    ) {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return;
        }
        let target_low = Self::sanitize_cutoff(low_hz, TRANSITION_OPEN_HZ);
        let target_high = Self::sanitize_cutoff(high_hz, TRANSITION_OFF_HZ);

        let mut frame_idx = 0;
        while frame_idx < frames {
            if self.frames_since_glide == 0 {
                self.step_glide(target_low, target_high);
            }
            let chunk = (GLIDE_FRAMES - self.frames_since_glide).min(frames - frame_idx);
            let run_lp = !self.lp_parked(target_low);
            let run_hp = !self.hp_parked(target_high);

            if !run_lp && !run_hp {
                frame_idx += chunk;
                self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
                continue;
            }

            for _ in 0..chunk {
                let mut xl = if left[frame_idx].is_finite() {
                    left[frame_idx] as f64
                } else {
                    0.0
                };
                let mut xr = if right[frame_idx].is_finite() {
                    right[frame_idx] as f64
                } else {
                    0.0
                };

                if run_lp {
                    xl = self.lp_states[0][0].process_lp(xl, &self.lp_coeffs[0]);
                    xl = self.lp_states[1][0].process_lp(xl, &self.lp_coeffs[1]);
                    xr = self.lp_states[0][1].process_lp(xr, &self.lp_coeffs[0]);
                    xr = self.lp_states[1][1].process_lp(xr, &self.lp_coeffs[1]);
                }
                if run_hp {
                    xl = self.hp_states[0][0].process_hp(xl, &self.hp_coeffs[0]);
                    xl = self.hp_states[1][0].process_hp(xl, &self.hp_coeffs[1]);
                    xr = self.hp_states[0][1].process_hp(xr, &self.hp_coeffs[0]);
                    xr = self.hp_states[1][1].process_hp(xr, &self.hp_coeffs[1]);
                }

                left[frame_idx] = if xl.is_finite() { xl as f32 } else { 0.0 };
                right[frame_idx] = if xr.is_finite() { xr as f32 } else { 0.0 };
                frame_idx += 1;
            }
            self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
        }

        self.flush_denormals();
    }

    /// Processes interleaved Float32 samples in place.
    pub fn process_interleaved(&mut self, samples: &mut [f32], low_hz: f32, high_hz: f32) {
        let ch_count = self.channels;
        if samples.is_empty() || ch_count == 0 {
            return;
        }
        let frames = samples.len() / ch_count;
        if frames == 0 {
            return;
        }
        let target_low = Self::sanitize_cutoff(low_hz, TRANSITION_OPEN_HZ);
        let target_high = Self::sanitize_cutoff(high_hz, TRANSITION_OFF_HZ);

        let mut frame_idx = 0;
        while frame_idx < frames {
            if self.frames_since_glide == 0 {
                self.step_glide(target_low, target_high);
            }
            let chunk = (GLIDE_FRAMES - self.frames_since_glide).min(frames - frame_idx);
            let run_lp = !self.lp_parked(target_low);
            let run_hp = !self.hp_parked(target_high);

            if !run_lp && !run_hp {
                frame_idx += chunk;
                self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
                continue;
            }

            for _ in 0..chunk {
                let base = frame_idx * ch_count;
                for c in 0..ch_count {
                    let mut x = if samples[base + c].is_finite() {
                        samples[base + c] as f64
                    } else {
                        0.0
                    };
                    if run_lp {
                        x = self.lp_states[0][c].process_lp(x, &self.lp_coeffs[0]);
                        x = self.lp_states[1][c].process_lp(x, &self.lp_coeffs[1]);
                    }
                    if run_hp {
                        x = self.hp_states[0][c].process_hp(x, &self.hp_coeffs[0]);
                        x = self.hp_states[1][c].process_hp(x, &self.hp_coeffs[1]);
                    }
                    samples[base + c] = if x.is_finite() { x as f32 } else { 0.0 };
                }
                frame_idx += 1;
            }
            self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
        }

        self.flush_denormals();
    }

    fn flush_denormals(&mut self) {
        for stage in &mut self.lp_states {
            for ch in &mut stage[..self.channels] {
                ch.flush_denormals();
            }
        }
        for stage in &mut self.hp_states {
            for ch in &mut stage[..self.channels] {
                ch.flush_denormals();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::TAU;

    fn rms(s: &[f32]) -> f32 {
        let sum: f64 = s.iter().map(|&v| (v as f64) * (v as f64)).sum();
        (sum / s.len() as f64).sqrt() as f32
    }

    #[test]
    fn equal_power_and_harmonic_preserve_constant_power() {
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            for curve in [CrossfadeCurve::EqualPower, CrossfadeCurve::Harmonic] {
                let (g_out, g_in) = compute_crossfade_gains(t, curve);
                let power = g_out * g_out + g_in * g_in;
                assert!(
                    (power - 1.0).abs() < 1e-5,
                    "curve {curve:?} at t={t} power={power}"
                );
            }
        }
    }

    #[test]
    fn transition_lpf_attenuates_high_freq_at_24db_per_octave() {
        let sr = 48_000.0_f32;
        let mut filt = TransitionFilter::new(sr, 2);
        // Set LPF to 1000 Hz, HPF parked at 20 Hz
        filt.flush(1000.0, TRANSITION_OFF_HZ);

        // Test 4000 Hz (2 octaves above 1000 Hz) -> should attenuate by ~48 dB (actually slightly more due to bilinear warping)
        let frames = 4096;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| (TAU * 4000.0 * i as f32 / sr).sin())
            .collect();
        let mut right = left.clone();
        let in_rms = rms(&left[frames / 2..]);
        filt.process_planar_stereo(&mut left, &mut right, 1000.0, TRANSITION_OFF_HZ);
        let out_rms = rms(&left[frames / 2..]);
        let atten_db = 20.0 * (out_rms / in_rms).log10();
        assert!(
            atten_db < -45.0,
            "expected >= 45 dB attenuation 2 octaves above LPF, got {atten_db} dB"
        );

        // Test 250 Hz (2 octaves below 1000 Hz) -> should pass near 0 dB
        filt.flush(1000.0, TRANSITION_OFF_HZ);
        let mut lo_l: Vec<f32> = (0..frames)
            .map(|i| (TAU * 250.0 * i as f32 / sr).sin())
            .collect();
        let mut lo_r = lo_l.clone();
        let lo_in = rms(&lo_l[frames / 2..]);
        filt.process_planar_stereo(&mut lo_l, &mut lo_r, 1000.0, TRANSITION_OFF_HZ);
        let lo_out = rms(&lo_l[frames / 2..]);
        let lo_db = 20.0 * (lo_out / lo_in).log10();
        assert!(
            lo_db.abs() < 0.2,
            "expected ~0 dB passband at 250 Hz, got {lo_db} dB"
        );
    }

    #[test]
    fn transition_hpf_attenuates_sub_bass() {
        let sr = 48_000.0_f32;
        let mut filt = TransitionFilter::with_kind(sr, 2, TransitionFilterKind::LinkwitzRiley24);
        filt.flush(TRANSITION_OPEN_HZ, 400.0);

        let frames = 4096;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| (TAU * 100.0 * i as f32 / sr).sin())
            .collect();
        let mut right = left.clone();
        let in_rms = rms(&left[frames / 2..]);
        filt.process_planar_stereo(&mut left, &mut right, TRANSITION_OPEN_HZ, 400.0);
        let out_rms = rms(&left[frames / 2..]);
        let atten_db = 20.0 * (out_rms / in_rms).log10();
        assert!(
            atten_db < -42.0,
            "expected >42 dB LR4 HPF attenuation at 100 Hz (cutoff 400 Hz), got {atten_db} dB"
        );
    }
}
