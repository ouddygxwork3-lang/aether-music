//! 10-band Trapezoidal Cytomic State-Variable Filter (SVF) Equalizer
//! with 64-frame smooth parameter gliding, auto-preamp makeup, Dynamic Tone Pad,
//! built-in studio presets, exact digital complex magnitude response calculation,
//! and integrated soft-knee peak limiter.

use core::f64::consts::PI;

use crate::limiter::PeakLimiter;

/// Number of parametric EQ bands.
pub const EQ_BAND_COUNT: usize = 10;

/// Canonical 10-band center frequencies in Hz.
pub const EQ_BAND_FREQUENCIES: [f32; EQ_BAND_COUNT] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Default Q factors (LowShelf @ 32 Hz, Bell @ 64..8000 Hz, HighShelf @ 16 kHz).
pub const EQ_DEFAULT_QS: [f32; EQ_BAND_COUNT] = [
    0.80, 1.20, 1.20, 1.20, 1.20, 1.20, 1.20, 1.20, 1.20, 0.80,
];

/// Minimum allowed gain per band in dB.
pub const EQ_GAIN_MIN_DB: f32 = -12.0;
/// Maximum allowed gain per band in dB.
pub const EQ_GAIN_MAX_DB: f32 = 12.0;

const Q_MIN: f32 = 0.25;
const Q_MAX: f32 = 10.0;
const GLIDE_FRAMES: usize = 64;
const GLIDE_RATE: f64 = 0.08;
const DENORMAL_FLOOR: f64 = 1e-12;
const SETTLED_DB: f64 = 0.01;
const SETTLED_BALANCE: f64 = 0.0005;
const SETTLED_Q: f64 = 1e-4;
const PREAMP_SAMPLE_POINTS: usize = 96;
const DEFAULT_PREAMP_SR: f32 = 48_000.0;
const MAX_CHANNELS: usize = 8;

/// Filter topology for an EQ band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum FilterKind {
    LowShelf,
    Bell,
    HighShelf,
}

/// Canonical filter kind for each of the 10 bands.
pub const EQ_BAND_KINDS: [FilterKind; EQ_BAND_COUNT] = [
    FilterKind::LowShelf,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::Bell,
    FilterKind::HighShelf,
];

/// Built-in 10-band studio EQ preset definition.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct EqPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub gains: [f32; EQ_BAND_COUNT],
}

/// All built-in EQ presets (covering all 15 studio presets + spec `jazz`/`loudness`).
const BUILTIN_PRESETS: &[EqPreset] = &[
    EqPreset {
        id: "flat",
        name: "Flat",
        gains: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqPreset {
        id: "bass_boost",
        name: "Bass Boost",
        gains: [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqPreset {
        id: "vocal",
        name: "Vocal",
        gains: [-3.0, -2.0, -0.5, 1.0, 2.5, 3.5, 3.0, 1.5, 0.0, -1.0],
    },
    EqPreset {
        id: "studio",
        name: "Studio",
        gains: [1.0, 0.5, 0.0, -0.5, 0.0, 0.5, 1.0, 1.5, 1.0, 1.5],
    },
    EqPreset {
        id: "club",
        name: "Club",
        gains: [6.5, 5.5, 3.0, 0.5, -1.0, 0.0, 1.5, 2.5, 3.5, 3.0],
    },
    EqPreset {
        id: "acoustic",
        name: "Acoustic",
        gains: [3.0, 2.0, 1.0, 0.5, 1.0, 1.5, 2.5, 2.0, 1.5, 1.0],
    },
    EqPreset {
        id: "late_night",
        name: "Late Night",
        gains: [3.0, 2.0, 1.0, 0.5, 1.0, 1.5, 1.0, -0.5, -2.0, -3.5],
    },
    EqPreset {
        id: "electronic",
        name: "Electronic",
        gains: [5.5, 4.5, 2.0, -0.5, -1.5, 0.0, 1.5, 3.0, 4.0, 4.5],
    },
    EqPreset {
        id: "classical",
        name: "Classical",
        gains: [3.5, 2.5, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.5],
    },
    EqPreset {
        id: "rock",
        name: "Rock",
        gains: [4.5, 3.5, 1.5, -1.0, -1.5, -0.5, 1.5, 3.0, 3.5, 3.5],
    },
    EqPreset {
        id: "hip_hop",
        name: "Hip-Hop",
        gains: [6.0, 5.0, 3.0, 0.5, -1.0, -0.5, 1.0, 2.0, 2.5, 2.0],
    },
    EqPreset {
        id: "rnb",
        name: "R&B",
        gains: [5.0, 4.0, 2.5, 0.5, -0.5, 1.0, 2.0, 1.5, 2.0, 2.5],
    },
    EqPreset {
        id: "podcast",
        name: "Podcast",
        gains: [-4.0, -3.0, -1.5, 0.5, 2.0, 3.5, 4.0, 2.5, 0.5, -1.5],
    },
    EqPreset {
        id: "treble_boost",
        name: "Treble Boost",
        gains: [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.5],
    },
    EqPreset {
        id: "spatial_warmth",
        name: "Spatial Warmth",
        gains: [2.5, 2.0, 1.5, 1.0, 0.5, 0.0, -0.5, 1.0, 2.0, 3.0],
    },
    EqPreset {
        id: "jazz",
        name: "Jazz",
        gains: [3.0, 2.0, 1.0, 0.5, 0.0, 1.0, 1.5, 2.0, 2.5, 2.0],
    },
    EqPreset {
        id: "loudness",
        name: "Loudness",
        gains: [6.0, 4.5, 2.0, 0.0, -1.5, -1.5, 0.0, 2.0, 4.5, 5.5],
    },
];

/// Returns the canonical 10-band center frequencies in Hz.
#[inline]
pub fn eq_band_frequencies() -> [f32; EQ_BAND_COUNT] {
    EQ_BAND_FREQUENCIES
}

/// Returns the default Q factor for each of the 10 bands.
#[inline]
pub fn eq_default_qs() -> [f32; EQ_BAND_COUNT] {
    EQ_DEFAULT_QS
}

/// Returns the complete list of built-in studio EQ presets.
#[inline]
pub fn eq_presets() -> &'static [EqPreset] {
    BUILTIN_PRESETS
}

/// Looks up the 10-band gains (in dB) for a named preset. Unknown names fall back to `flat`.
pub fn eq_preset_bands(preset_name: &str) -> [f32; EQ_BAND_COUNT] {
    let normalized: String = preset_name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| match c {
            '-' | ' ' => '_',
            _ => c,
        })
        .collect();

    for preset in BUILTIN_PRESETS {
        if preset.id == normalized {
            return preset.gains;
        }
    }
    [0.0; EQ_BAND_COUNT]
}

/// Maps Dynamic Tone Pad coordinates (`x` in `[-5, 5]` warm↔bright, `y` in `[-5, 5]`
/// scooped↔forward, `focused`) into 10-band EQ gains clamped to `[-12, 12]` dB.
pub fn eq_tone_to_bands(x: f32, y: f32, focused: bool) -> [f32; EQ_BAND_COUNT] {
    let x = if x.is_finite() {
        x.clamp(-5.0, 5.0)
    } else {
        0.0
    };
    let y = if y.is_finite() {
        y.clamp(-5.0, 5.0)
    } else {
        0.0
    };

    let tilt = x * 1.2;
    let contour = y * 1.2;

    let low_weights = [1.0_f32, 0.8, 0.45];
    let mid_weights = if focused {
        [0.25_f32, 0.85, 1.0, 0.55]
    } else {
        [0.6_f32, 0.9, 1.0, 0.75]
    };
    let high_weights = [0.45_f32, 0.8, 1.0];

    let mut bands = [0.0_f32; EQ_BAND_COUNT];
    for i in 0..3 {
        bands[i] = (-tilt * low_weights[i]).clamp(EQ_GAIN_MIN_DB, EQ_GAIN_MAX_DB);
    }
    for i in 0..4 {
        bands[3 + i] = (contour * mid_weights[i]).clamp(EQ_GAIN_MIN_DB, EQ_GAIN_MAX_DB);
    }
    for i in 0..3 {
        bands[7 + i] = (tilt * high_weights[i]).clamp(EQ_GAIN_MIN_DB, EQ_GAIN_MAX_DB);
    }
    bands
}

/// Generates `num_points` logarithmically spaced frequencies from 20 Hz to 20,000 Hz.
pub fn eq_frequency_grid(num_points: usize) -> Vec<f32> {
    if num_points == 0 {
        return Vec::new();
    }
    if num_points == 1 {
        return vec![1000.0];
    }
    let f_min = 20.0_f64;
    let f_max = 20_000.0_f64;
    let ratio = f_max / f_min;
    let denom = (num_points - 1) as f64;
    (0..num_points)
        .map(|i| (f_min * ratio.powf(i as f64 / denom)) as f32)
        .collect()
}

/// Sanitizes an optional slice of band gains into a 10-element clamped array.
fn normalize_gains(gains_db: &[f32]) -> [f64; EQ_BAND_COUNT] {
    let mut out = [0.0_f64; EQ_BAND_COUNT];
    for (i, slot) in out.iter_mut().enumerate() {
        if let Some(&v) = gains_db.get(i) {
            if v.is_finite() {
                *slot = v.clamp(EQ_GAIN_MIN_DB, EQ_GAIN_MAX_DB) as f64;
            }
        }
    }
    out
}

/// Sanitizes an optional slice of band Q values into a 10-element clamped array.
fn normalize_qs(qs: &[f32]) -> [f64; EQ_BAND_COUNT] {
    let mut out = [0.0_f64; EQ_BAND_COUNT];
    for (i, slot) in out.iter_mut().enumerate() {
        let default_q = EQ_DEFAULT_QS[i];
        let q = qs
            .get(i)
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(default_q)
            .clamp(Q_MIN, Q_MAX);
        *slot = q as f64;
    }
    out
}

#[inline]
fn sanitize_sample_rate(sample_rate: f32) -> f64 {
    if sample_rate.is_finite() && sample_rate > 0.0 {
        (sample_rate as f64).clamp(8_000.0, 384_000.0)
    } else {
        DEFAULT_PREAMP_SR as f64
    }
}

/// Cytomic / Andrew Simper trapezoidal SVF coefficients for one filter band.
#[derive(Debug, Clone, Copy)]
struct SvfCoeffs {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    m0: f64,
    m1: f64,
    m2: f64,
    active: bool,
}

impl SvfCoeffs {
    const BYPASS: Self = Self {
        g: 0.0,
        k: 1.0,
        a1: 1.0,
        a2: 0.0,
        a3: 0.0,
        m0: 1.0,
        m1: 0.0,
        m2: 0.0,
        active: false,
    };

    fn compute(kind: FilterKind, freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::BYPASS;
        }
        let fc = freq_hz.clamp(10.0, 0.45 * sample_rate);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let base = (PI * fc / sample_rate).tan();

        let (g, k, m0, m1, m2) = match kind {
            FilterKind::Bell => {
                let g = base;
                let k = 1.0 / (q * a);
                (g, k, 1.0, k * (a * a - 1.0), 0.0)
            }
            FilterKind::LowShelf => {
                let g = base / a.sqrt();
                let k = 1.0 / q;
                (g, k, 1.0, k * (a - 1.0), a * a - 1.0)
            }
            FilterKind::HighShelf => {
                let g = base * a.sqrt();
                let k = 1.0 / q;
                (g, k, a * a, k * (1.0 - a) * a, 1.0 - a * a)
            }
        };

        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        Self {
            g,
            k,
            a1,
            a2,
            a3,
            m0,
            m1,
            m2,
            active: true,
        }
    }

    /// Evaluates exact digital squared magnitude `|H(e^{j 2π f/sr})|^2` of this trapezoidal SVF.
    #[inline]
    fn magnitude_sq(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        if !self.active {
            return 1.0;
        }
        let f = freq_hz.clamp(1.0, 0.499 * sample_rate);
        let t = (PI * f / sample_rate).tan();
        let t2 = t * t;
        let g2 = self.g * self.g;

        let nr = self.m0 * (g2 - t2) + self.m2 * g2;
        let ni = (self.m0 * self.k + self.m1) * self.g * t;
        let dr = g2 - t2;
        let di = self.k * self.g * t;

        let denom = dr * dr + di * di;
        if denom <= 1e-30 {
            1.0
        } else {
            ((nr * nr + ni * ni) / denom).max(1e-18)
        }
    }
}

/// Evaluates the exact summed 10-band digital SVF magnitude response (in dB, excluding preamp)
/// at arbitrary frequencies `freqs_hz`.
pub fn compute_eq_response_at_frequencies(
    gains_db: &[f32],
    qs: &[f32],
    sample_rate: f32,
    freqs_hz: &[f32],
) -> Vec<f32> {
    let sr = sanitize_sample_rate(sample_rate);
    let gains = normalize_gains(gains_db);
    let q_vals = normalize_qs(qs);

    let mut coeffs = [SvfCoeffs::BYPASS; EQ_BAND_COUNT];
    for i in 0..EQ_BAND_COUNT {
        coeffs[i] = SvfCoeffs::compute(
            EQ_BAND_KINDS[i],
            EQ_BAND_FREQUENCIES[i] as f64,
            gains[i],
            q_vals[i],
            sr,
        );
    }

    freqs_hz
        .iter()
        .map(|&f| {
            let f_eval = if f.is_finite() && f > 0.0 {
                f as f64
            } else {
                20.0
            };
            let mut total_db = 0.0_f64;
            for c in &coeffs {
                if c.active {
                    total_db += 10.0 * c.magnitude_sq(f_eval, sr).log10();
                }
            }
            total_db as f32
        })
        .collect()
}

/// Evaluates the exact summed 10-band SVF magnitude response (in dB, excluding preamp)
/// over `num_points` logarithmically spaced frequencies from 20 Hz to 20,000 Hz.
pub fn compute_eq_response_db(
    gains_db: &[f32],
    qs: &[f32],
    sample_rate: f32,
    num_points: usize,
) -> Vec<f32> {
    let grid = eq_frequency_grid(num_points);
    compute_eq_response_at_frequencies(gains_db, qs, sample_rate, &grid)
}

/// Computes recommended auto-preamp attenuation in dB (`<= 0.0`):
/// `-0.5 * max(0, max_response_db_over_96_log_points)`.
pub fn compute_eq_preamp_db(gains_db: &[f32], qs: &[f32]) -> f32 {
    compute_eq_preamp_db_at_rate(gains_db, qs, DEFAULT_PREAMP_SR)
}

/// Same as [`compute_eq_preamp_db`] evaluated at a specific sample rate.
pub fn compute_eq_preamp_db_at_rate(gains_db: &[f32], qs: &[f32], sample_rate: f32) -> f32 {
    let resp = compute_eq_response_db(gains_db, qs, sample_rate, PREAMP_SAMPLE_POINTS);
    let peak_boost = resp.into_iter().fold(0.0_f32, f32::max);
    if peak_boost <= 0.0 {
        0.0
    } else {
        -0.5 * peak_boost
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct SvfState {
    ic1: f64,
    ic2: f64,
}

impl SvfState {
    #[inline]
    fn process(&mut self, input: f64, c: &SvfCoeffs) -> f64 {
        let v3 = input - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        c.m0 * input + c.m1 * v1 + c.m2 * v2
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

/// Real-time 10-band trapezoidal Cytomic SVF Equalizer with 64-frame smooth
/// parameter gliding, auto-preamp makeup, stereo balance, and soft-knee peak limiter.
pub struct Equalizer {
    sample_rate: f64,
    channels: usize,

    enabled: bool,
    auto_preamp: bool,
    manual_preamp_db: f64,
    limiter_enabled: bool,

    // Target parameters (stored when enabled)
    raw_target_gains: [f64; EQ_BAND_COUNT],
    raw_target_qs: [f64; EQ_BAND_COUNT],
    raw_target_balance: f64,

    // Effective target parameters (zeros when disabled for click-free bypass glide)
    target_gains: [f64; EQ_BAND_COUNT],
    target_qs: [f64; EQ_BAND_COUNT],
    target_balance: f64,
    target_preamp_db: f64,

    // Currently active gliding parameters
    cur_gains: [f64; EQ_BAND_COUNT],
    cur_qs: [f64; EQ_BAND_COUNT],
    cur_balance: f64,
    cur_preamp_db: f64,

    // Precomputed filter coefficients & per-channel integrator states
    coeffs: [SvfCoeffs; EQ_BAND_COUNT],
    states: [[SvfState; MAX_CHANNELS]; EQ_BAND_COUNT],

    frames_since_glide: usize,
    settled_flat: bool,
    limiter: PeakLimiter,
}

impl Equalizer {
    /// Creates a new 10-band SVF equalizer initialized flat (0 dB, unity gain).
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        let ch = channels.clamp(1, MAX_CHANNELS);
        let default_qs = normalize_qs(&[]);

        Self {
            sample_rate: sr,
            channels: ch,
            enabled: false,
            auto_preamp: true,
            manual_preamp_db: 0.0,
            limiter_enabled: true,
            raw_target_gains: [0.0; EQ_BAND_COUNT],
            raw_target_qs: default_qs,
            raw_target_balance: 0.0,
            target_gains: [0.0; EQ_BAND_COUNT],
            target_qs: default_qs,
            target_balance: 0.0,
            target_preamp_db: 0.0,
            cur_gains: [0.0; EQ_BAND_COUNT],
            cur_qs: default_qs,
            cur_balance: 0.0,
            cur_preamp_db: 0.0,
            coeffs: [SvfCoeffs::BYPASS; EQ_BAND_COUNT],
            states: [[SvfState::default(); MAX_CHANNELS]; EQ_BAND_COUNT],
            frames_since_glide: 0,
            settled_flat: true,
            limiter: PeakLimiter::new(sr as f32),
        }
    }

    /// Returns the configured sample rate in Hz.
    #[inline]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate as f32
    }

    /// Returns the configured channel count.
    #[inline]
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Returns whether the EQ is currently enabled.
    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns whether the integrated peak limiter is enabled.
    #[inline]
    pub fn is_limiter_enabled(&self) -> bool {
        self.limiter_enabled
    }

    /// Returns the target preamp attenuation/gain in dB (<= 0.0 under auto-preamp).
    #[inline]
    pub fn preamp_db(&self) -> f32 {
        self.target_preamp_db as f32
    }

    /// Enables or disables the integrated soft-knee peak limiter.
    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        self.limiter_enabled = enabled;
        if !enabled {
            self.limiter.reset();
        }
    }

    /// Enables or disables auto-preamp makeup (enabled by default).
    pub fn set_auto_preamp(&mut self, enabled: bool) {
        self.auto_preamp = enabled;
        self.recompute_effective_targets();
    }

    /// Sets a manual preamp gain in dB (used when auto-preamp is disabled).
    pub fn set_manual_preamp_db(&mut self, preamp_db: f32) {
        self.manual_preamp_db = if preamp_db.is_finite() {
            preamp_db.clamp(-24.0, 12.0) as f64
        } else {
            0.0
        };
        self.recompute_effective_targets();
    }

    /// Updates target EQ band gains (len 10), optional Q values (len 0 or 10),
    /// stereo balance (`[-1.0, 1.0]`), and enabled flag.
    ///
    /// Parameters glide smoothly toward the new targets every 64 frames.
    pub fn set_parameters(&mut self, gains_db: &[f32], qs: &[f32], balance: f32, enabled: bool) {
        self.raw_target_gains = normalize_gains(gains_db);
        self.raw_target_qs = normalize_qs(qs);
        self.raw_target_balance = if balance.is_finite() {
            balance.clamp(-1.0, 1.0) as f64
        } else {
            0.0
        };
        self.enabled = enabled;
        self.recompute_effective_targets();
    }

    fn recompute_effective_targets(&mut self) {
        if self.enabled {
            self.target_gains = self.raw_target_gains;
            self.target_qs = self.raw_target_qs;
            self.target_balance = self.raw_target_balance;
            self.target_preamp_db = if self.auto_preamp {
                let g32 = self.target_gains.map(|v| v as f32);
                let q32 = self.target_qs.map(|v| v as f32);
                compute_eq_preamp_db_at_rate(&g32, &q32, self.sample_rate as f32) as f64
            } else {
                self.manual_preamp_db
            };
        } else {
            self.target_gains = [0.0; EQ_BAND_COUNT];
            self.target_qs = self.raw_target_qs;
            self.target_balance = 0.0;
            self.target_preamp_db = 0.0;
        }
        self.update_settled_flat();
    }

    /// Immediately snaps gliding parameters to their targets without waiting for ramp convergence.
    pub fn snap_to_targets(&mut self) {
        self.cur_gains = self.target_gains;
        self.cur_qs = self.target_qs;
        self.cur_balance = self.target_balance;
        self.cur_preamp_db = self.target_preamp_db;
        self.frames_since_glide = 0;
        self.rebuild_coeffs();
        self.update_settled_flat();
    }

    /// Clears all filter integrator states, resets the limiter envelope, and snaps
    /// parameters to their current targets.
    pub fn flush(&mut self) {
        for band in &mut self.states {
            for ch in band {
                ch.clear();
            }
        }
        self.limiter.reset();
        self.snap_to_targets();
    }

    fn rebuild_coeffs(&mut self) {
        for i in 0..EQ_BAND_COUNT {
            self.coeffs[i] = SvfCoeffs::compute(
                EQ_BAND_KINDS[i],
                EQ_BAND_FREQUENCIES[i] as f64,
                self.cur_gains[i],
                self.cur_qs[i],
                self.sample_rate,
            );
        }
    }

    fn update_settled_flat(&mut self) {
        let mut flat = self.cur_balance.abs() < SETTLED_BALANCE
            && self.target_balance.abs() < SETTLED_BALANCE
            && self.cur_preamp_db.abs() < SETTLED_DB
            && self.target_preamp_db.abs() < SETTLED_DB;

        if flat {
            for i in 0..EQ_BAND_COUNT {
                if self.cur_gains[i].abs() >= SETTLED_DB
                    || self.target_gains[i].abs() >= SETTLED_DB
                {
                    flat = false;
                    break;
                }
            }
        }
        self.settled_flat = flat;
    }

    fn step_glide(&mut self) {
        let mut changed = false;

        for i in 0..EQ_BAND_COUNT {
            let dg = self.target_gains[i] - self.cur_gains[i];
            if dg.abs() > 0.0 {
                let next = self.cur_gains[i] + dg * GLIDE_RATE;
                self.cur_gains[i] = if (self.target_gains[i] - next).abs() < SETTLED_DB {
                    self.target_gains[i]
                } else {
                    next
                };
                changed = true;
            }

            let dq = self.target_qs[i] - self.cur_qs[i];
            if dq.abs() > 0.0 {
                let next_ln =
                    self.cur_qs[i].ln() + (self.target_qs[i].ln() - self.cur_qs[i].ln()) * GLIDE_RATE;
                let next = next_ln.exp();
                self.cur_qs[i] = if (self.target_qs[i] - next).abs() < SETTLED_Q {
                    self.target_qs[i]
                } else {
                    next
                };
                changed = true;
            }
        }

        let db = self.target_balance - self.cur_balance;
        if db.abs() > 0.0 {
            let next = self.cur_balance + db * GLIDE_RATE;
            self.cur_balance = if (self.target_balance - next).abs() < SETTLED_BALANCE {
                self.target_balance
            } else {
                next
            };
            changed = true;
        }

        let dp = self.target_preamp_db - self.cur_preamp_db;
        if dp.abs() > 0.0 {
            let next = self.cur_preamp_db + dp * GLIDE_RATE;
            self.cur_preamp_db = if (self.target_preamp_db - next).abs() < SETTLED_DB {
                self.target_preamp_db
            } else {
                next
            };
            changed = true;
        }

        if changed {
            self.rebuild_coeffs();
            self.update_settled_flat();
        }
    }

    #[inline]
    fn channel_gain(&self, ch: usize) -> f64 {
        let preamp_lin = 10.0_f64.powf(self.cur_preamp_db / 20.0);
        if self.channels == 2 {
            let bal = self.cur_balance;
            let pan = if ch == 0 {
                (1.0 - bal).min(1.0)
            } else {
                (1.0 + bal).min(1.0)
            };
            preamp_lin * pan
        } else {
            preamp_lin
        }
    }

    /// Processes interleaved Float32 samples in place (`samples.len()` should be a multiple
    /// of `channels`). Returns `true` if audio was shaped by EQ or limiter (`false` = flat bypass).
    pub fn process_interleaved(&mut self, samples: &mut [f32]) -> bool {
        let ch_count = self.channels;
        if samples.is_empty() || ch_count == 0 {
            return false;
        }

        let frames = samples.len() / ch_count;
        if frames == 0 {
            return false;
        }

        if self.settled_flat {
            if self.limiter_enabled {
                return self.limiter.process_interleaved(samples, ch_count);
            }
            return false;
        }

        let mut frame_idx = 0;
        while frame_idx < frames {
            if self.frames_since_glide == 0 {
                self.step_glide();
                if self.settled_flat {
                    let rem = &mut samples[frame_idx * ch_count..];
                    if self.limiter_enabled {
                        self.limiter.process_interleaved(rem, ch_count);
                    }
                    return true;
                }
            }

            let chunk = (GLIDE_FRAMES - self.frames_since_glide).min(frames - frame_idx);
            let mut ch_gains = [1.0_f64; MAX_CHANNELS];
            for c in 0..ch_count {
                ch_gains[c] = self.channel_gain(c);
            }

            for _ in 0..chunk {
                let base = frame_idx * ch_count;
                for c in 0..ch_count {
                    let raw = samples[base + c];
                    let mut x = if raw.is_finite() { raw as f64 } else { 0.0 };
                    for b in 0..EQ_BAND_COUNT {
                        if self.coeffs[b].active {
                            x = self.states[b][c].process(x, &self.coeffs[b]);
                        }
                    }
                    x *= ch_gains[c];
                    samples[base + c] = if x.is_finite() { x as f32 } else { 0.0 };
                }
                if self.limiter_enabled {
                    self.limiter
                        .process_frame_slice(&mut samples[base..base + ch_count]);
                }
                frame_idx += 1;
            }

            self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
        }

        self.flush_denormals();
        true
    }

    /// Processes planar stereo Float32 buffers in place (matches Web Audio AudioWorklet
    /// 128-sample blocks). Returns `true` if audio was shaped (`false` = flat bypass).
    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) -> bool {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return false;
        }

        if self.settled_flat {
            if self.limiter_enabled {
                return self
                    .limiter
                    .process_planar_stereo(&mut left[..frames], &mut right[..frames]);
            }
            return false;
        }

        let mut frame_idx = 0;
        while frame_idx < frames {
            if self.frames_since_glide == 0 {
                self.step_glide();
                if self.settled_flat {
                    if self.limiter_enabled {
                        self.limiter.process_planar_stereo(
                            &mut left[frame_idx..frames],
                            &mut right[frame_idx..frames],
                        );
                    }
                    return true;
                }
            }

            let chunk = (GLIDE_FRAMES - self.frames_since_glide).min(frames - frame_idx);
            let preamp_lin = 10.0_f64.powf(self.cur_preamp_db / 20.0);
            let gain_l = preamp_lin * (1.0 - self.cur_balance).min(1.0);
            let gain_r = preamp_lin * (1.0 + self.cur_balance).min(1.0);

            for _ in 0..chunk {
                let raw_l = left[frame_idx];
                let raw_r = right[frame_idx];
                let mut xl = if raw_l.is_finite() { raw_l as f64 } else { 0.0 };
                let mut xr = if raw_r.is_finite() { raw_r as f64 } else { 0.0 };

                for b in 0..EQ_BAND_COUNT {
                    if self.coeffs[b].active {
                        xl = self.states[b][0].process(xl, &self.coeffs[b]);
                        xr = self.states[b][1].process(xr, &self.coeffs[b]);
                    }
                }

                xl *= gain_l;
                xr *= gain_r;

                let mut out_l = if xl.is_finite() { xl as f32 } else { 0.0 };
                let mut out_r = if xr.is_finite() { xr as f32 } else { 0.0 };

                if self.limiter_enabled {
                    let (ll, lr) = self.limiter.process_stereo_sample(out_l, out_r);
                    out_l = ll;
                    out_r = lr;
                }

                left[frame_idx] = out_l;
                right[frame_idx] = out_r;
                frame_idx += 1;
            }

            self.frames_since_glide = (self.frames_since_glide + chunk) % GLIDE_FRAMES;
        }

        self.flush_denormals();
        true
    }

    fn flush_denormals(&mut self) {
        for band in &mut self.states {
            for ch in &mut band[..self.channels.min(MAX_CHANNELS)] {
                ch.flush_denormals();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::TAU;

    fn sine_rms(samples: &[f32]) -> f32 {
        let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
        (sum_sq / samples.len() as f64).sqrt() as f32
    }

    #[test]
    fn flat_eq_is_unity_gain_within_0_01_db() {
        let sr = 48_000.0_f32;
        let mut eq = Equalizer::new(sr, 2);
        eq.set_parameters(&[0.0; EQ_BAND_COUNT], &[], 0.0, true);
        eq.snap_to_targets();

        // Frequency response curve check
        let resp = compute_eq_response_db(&[0.0; EQ_BAND_COUNT], &[], sr, 128);
        for db in &resp {
            assert!(db.abs() < 0.001, "expected 0 dB flat response, got {db}");
        }

        // Time-domain 1 kHz stereo sine wave check (amplitude 0.5, well below limiter knee)
        let frames = 4096;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| 0.5 * (TAU * 1000.0 * i as f32 / sr).sin())
            .collect();
        let mut right = left.clone();
        let in_rms = sine_rms(&left);

        let shaped = eq.process_planar_stereo(&mut left, &mut right);
        assert!(!shaped, "flat settled EQ below limiter knee should bypass");

        let out_rms = sine_rms(&left);
        let diff_db = 20.0 * (out_rms / in_rms).log10();
        assert!(
            diff_db.abs() <= 0.01,
            "flat EQ unity gain error {diff_db} dB > 0.01 dB"
        );
    }

    #[test]
    fn boost_1khz_by_12db_matches_response_and_time_domain() {
        let sr = 48_000.0_f32;
        let mut gains = [0.0_f32; EQ_BAND_COUNT];
        gains[5] = 12.0; // Slot 5 = 1000 Hz Bell

        // 1. Exact frequency response at 1000 Hz should be +12.0 dB
        let at_1k = compute_eq_response_at_frequencies(&gains, &[], sr, &[1000.0]);
        assert!(
            (at_1k[0] - 12.0).abs() < 0.02,
            "expected +12.0 dB at 1 kHz, got {}",
            at_1k[0]
        );

        // 2. Time-domain sine wave test (disable auto-preamp and use low input amplitude so limiter doesn't engage)
        let mut eq = Equalizer::new(sr, 2);
        eq.set_auto_preamp(false);
        eq.set_limiter_enabled(false);
        eq.set_parameters(&gains, &[], 0.0, true);
        eq.snap_to_targets();

        let frames = 8192;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| 0.05 * (TAU * 1000.0 * i as f32 / sr).sin())
            .collect();
        let mut right = left.clone();
        let in_rms = sine_rms(&left[frames / 2..]);

        let shaped = eq.process_planar_stereo(&mut left, &mut right);
        assert!(shaped);

        let out_rms = sine_rms(&left[frames / 2..]);
        let measured_db = 20.0 * (out_rms / in_rms).log10();
        assert!(
            (measured_db - 12.0).abs() < 0.05,
            "expected +12.0 dB time-domain boost at 1 kHz, got {measured_db} dB"
        );
    }

    #[test]
    fn auto_preamp_attenuates_boosts_by_half_peak() {
        let mut gains = [0.0_f32; EQ_BAND_COUNT];
        gains[5] = 12.0;
        let preamp = compute_eq_preamp_db(&gains, &[]);
        assert!(
            (preamp - (-6.0)).abs() < 0.05,
            "expected -6.0 dB auto-preamp for +12 dB peak, got {preamp}"
        );

        let cut = [-6.0_f32; EQ_BAND_COUNT];
        assert_eq!(compute_eq_preamp_db(&cut, &[]), 0.0);
    }

    #[test]
    fn smooth_64_frame_glide_avoids_step_discontinuity() {
        let sr = 48_000.0_f32;
        let mut eq = Equalizer::new(sr, 1);
        eq.set_auto_preamp(false);
        eq.set_limiter_enabled(false);

        let mut gains = [0.0_f32; EQ_BAND_COUNT];
        gains[5] = 12.0;
        eq.set_parameters(&gains, &[], 0.0, true);

        // Process 16384 frames of 1 kHz sine; early frames should have smaller gain than late frames
        let frames = 16384;
        let mut buf: Vec<f32> = (0..frames)
            .map(|i| 0.05 * (TAU * 1000.0 * i as f32 / sr).sin())
            .collect();
        let orig_rms = sine_rms(&buf[0..512]);
        eq.process_interleaved(&mut buf);

        let early_rms = sine_rms(&buf[0..512]);
        let late_rms = sine_rms(&buf[frames - 2048..]);
        let early_db = 20.0 * (early_rms / orig_rms).log10();
        let late_db = 20.0 * (late_rms / orig_rms).log10();

        assert!(
            early_db < 6.0 && early_db > 0.2,
            "expected smooth partial ramp early, got {early_db} dB"
        );
        assert!(
            (late_db - 12.0).abs() < 0.1,
            "expected full +12 dB after glide settles, got {late_db} dB"
        );
    }

    #[test]
    fn all_15_studio_and_spec_presets_resolve() {
        let required = [
            "flat",
            "bass_boost",
            "vocal",
            "studio",
            "club",
            "acoustic",
            "late_night",
            "electronic",
            "classical",
            "rock",
            "hip_hop",
            "rnb",
            "podcast",
            "treble_boost",
            "spatial_warmth",
            "jazz",
            "loudness",
        ];
        for name in required {
            let bands = eq_preset_bands(name);
            if name != "flat" {
                assert!(
                    bands.iter().any(|&v| v != 0.0),
                    "preset {name} unexpectedly resolved to all-zero flat"
                );
            }
            for &g in &bands {
                assert!((EQ_GAIN_MIN_DB..=EQ_GAIN_MAX_DB).contains(&g));
            }
        }
    }

    #[test]
    fn tone_pad_maps_warm_bright_and_contour() {
        let bright = eq_tone_to_bands(5.0, 0.0, false);
        assert!(bright[0] < -5.0 && bright[9] > 5.0);
        let warm = eq_tone_to_bands(-5.0, 0.0, false);
        assert!(warm[0] > 5.0 && warm[9] < -5.0);
        let vocal_forward = eq_tone_to_bands(0.0, 4.0, true);
        assert!(vocal_forward[5] > vocal_forward[3]);
    }

    #[test]
    fn equalizer_is_nan_and_inf_safe() {
        let mut eq = Equalizer::new(48_000.0, 2);
        eq.set_parameters(&[6.0; EQ_BAND_COUNT], &[], 0.0, true);
        eq.snap_to_targets();
        let mut left = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25, -0.25, 0.0];
        let mut right = [0.25, f32::NAN, -0.25, f32::INFINITY, 0.1, 0.0];
        eq.process_planar_stereo(&mut left, &mut right);
        for &s in left.iter().chain(right.iter()) {
            assert!(s.is_finite(), "output sample became non-finite: {s}");
        }
    }

    #[test]
    fn low_shelf_32hz_and_high_shelf_16khz_shape_extremes_accurately() {
        let sr = 48_000.0_f32;
        let mut lo_gains = [0.0_f32; EQ_BAND_COUNT];
        lo_gains[0] = 6.0; // LowShelf @ 32 Hz
        let lo_resp = compute_eq_response_at_frequencies(&lo_gains, &[], sr, &[10.0, 32.0, 2000.0]);
        assert!((lo_resp[0] - 6.0).abs() < 0.4, "DC/10Hz should approach +6 dB: {}", lo_resp[0]);
        assert!((lo_resp[1] - 3.0).abs() < 0.05, "32Hz midpoint should be +3 dB: {}", lo_resp[1]);
        assert!(lo_resp[2].abs() < 0.05, "2kHz should be ~0 dB: {}", lo_resp[2]);

        let mut hi_gains = [0.0_f32; EQ_BAND_COUNT];
        hi_gains[9] = -6.0; // HighShelf @ 16 kHz
        let hi_resp = compute_eq_response_at_frequencies(&hi_gains, &[], sr, &[100.0, 16000.0, 22000.0]);
        assert!(hi_resp[0].abs() < 0.05, "100Hz should be ~0 dB: {}", hi_resp[0]);
        assert!((hi_resp[1] - (-3.0)).abs() < 0.05, "16kHz midpoint should be -3 dB: {}", hi_resp[1]);
        assert!(hi_resp[2] < -5.2, "22kHz should approach -6 dB: {}", hi_resp[2]);
    }

    #[test]
    fn stereo_balance_and_interleaved_match_planar_exactly() {
        let sr = 48_000.0_f32;
        let gains = eq_preset_bands("electronic");

        let mut eq_planar = Equalizer::new(sr, 2);
        eq_planar.set_parameters(&gains, &[], 0.5, true); // attenuate left by 0.5, right = 1.0
        eq_planar.snap_to_targets();

        let mut eq_interleaved = Equalizer::new(sr, 2);
        eq_interleaved.set_parameters(&gains, &[], 0.5, true);
        eq_interleaved.snap_to_targets();

        let frames = 1024;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| 0.3 * (TAU * 500.0 * i as f32 / sr).sin())
            .collect();
        let mut right = left.clone();

        let mut interleaved = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            interleaved.push(left[i]);
            interleaved.push(right[i]);
        }

        eq_planar.process_planar_stereo(&mut left, &mut right);
        eq_interleaved.process_interleaved(&mut interleaved);

        for i in 0..frames {
            assert!((left[i] - interleaved[i * 2]).abs() < 1e-6);
            assert!((right[i] - interleaved[i * 2 + 1]).abs() < 1e-6);
        }

        // Balance = +0.5 means left gain is half of right gain -> -6.02 dB
        let rms_l = sine_rms(&left[frames / 2..]);
        let rms_r = sine_rms(&right[frames / 2..]);
        let ratio = rms_l / rms_r;
        assert!((ratio - 0.5).abs() < 0.01, "expected L/R ratio 0.5, got {ratio}");
    }
}
