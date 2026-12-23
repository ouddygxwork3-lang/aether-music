//! Soft-knee stereo-linked peak limiter (ceiling 0.985, ~100ms exponential release).
//!
//! Guarantees zero harsh clipping, C1-smooth soft-knee gain reduction above 0.90,
//! exact unity passthrough below 0.90, and full NaN/Inf sanitization.

/// Maximum allowed output peak amplitude (~ -0.13 dBFS).
pub const LIMITER_CEILING: f32 = 0.985;

/// Soft-knee engagement threshold (~ -0.92 dBFS). Below this level gain is 1.0.
pub const LIMITER_KNEE_START: f32 = 0.90;

/// Exponential release time constant in seconds.
pub const LIMITER_RELEASE_SECONDS: f32 = 0.10;

/// Soft-knee stereo-linked peak limiter with instant attack and smooth exponential release.
#[derive(Debug, Clone)]
pub struct PeakLimiter {
    gain: f64,
    release_coef: f64,
}

impl PeakLimiter {
    /// Creates a new peak limiter tuned to `sample_rate` Hz.
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            (sample_rate as f64).clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let release_coef = 1.0 - (-1.0 / (LIMITER_RELEASE_SECONDS as f64 * sr)).exp();
        Self {
            gain: 1.0,
            release_coef,
        }
    }

    /// Resets gain reduction envelope back to unity (`1.0`).
    #[inline]
    pub fn reset(&mut self) {
        self.gain = 1.0;
    }

    /// Returns the current linear gain factor in `(0.0, 1.0]`.
    #[inline]
    pub fn current_gain(&self) -> f32 {
        self.gain as f32
    }

    /// Computes C1-smooth soft-knee target gain that strictly keeps output `<= LIMITER_CEILING`.
    #[inline]
    fn target_gain_for_peak(peak: f64) -> f64 {
        let knee = LIMITER_KNEE_START as f64;
        let ceiling = LIMITER_CEILING as f64;
        if peak <= knee {
            return 1.0;
        }
        let headroom = ceiling - knee;
        let excess = peak - knee;
        let compressed = knee + headroom * (excess / headroom).tanh();
        (compressed / peak).min(ceiling / peak)
    }

    #[inline]
    fn update_envelope(&mut self, peak: f64) -> f64 {
        let target = Self::target_gain_for_peak(peak);
        if target < self.gain {
            // Instant attack prevents any transient overshoot above ceiling
            self.gain = target;
        } else if self.gain < 1.0 {
            self.gain += (target - self.gain) * self.release_coef;
            if (1.0 - self.gain) < 1e-6 && target >= 1.0 {
                self.gain = 1.0;
            }
        }
        self.gain
    }

    /// Processes a single stereo sample pair in place.
    #[inline]
    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let l = if left.is_finite() { left as f64 } else { 0.0 };
        let r = if right.is_finite() { right as f64 } else { 0.0 };
        let peak = l.abs().max(r.abs());
        let g = self.update_envelope(peak);
        ((l * g) as f32, (r * g) as f32)
    }

    /// Processes a single multi-channel frame slice in place.
    #[inline]
    pub fn process_frame_slice(&mut self, frame: &mut [f32]) -> bool {
        let mut peak = 0.0_f64;
        let mut sanitized = false;
        for s in frame.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
                sanitized = true;
            } else {
                peak = peak.max((*s as f64).abs());
            }
        }
        let g = self.update_envelope(peak);
        if g < 1.0 {
            for s in frame.iter_mut() {
                *s = (*s as f64 * g) as f32;
            }
            true
        } else {
            sanitized
        }
    }

    /// Processes interleaved Float32 samples in place. Returns `true` if any limiting occurred.
    pub fn process_interleaved(&mut self, samples: &mut [f32], channels: usize) -> bool {
        if samples.is_empty() || channels == 0 {
            return false;
        }
        let mut engaged = false;
        for frame in samples.chunks_exact_mut(channels) {
            if self.process_frame_slice(frame) {
                engaged = true;
            }
        }
        engaged
    }

    /// Processes planar stereo buffers in place. Returns `true` if any limiting occurred.
    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) -> bool {
        let frames = left.len().min(right.len());
        let mut engaged = false;
        for i in 0..frames {
            let l_raw = left[i];
            let r_raw = right[i];
            let l = if l_raw.is_finite() {
                l_raw as f64
            } else {
                engaged = true;
                0.0
            };
            let r = if r_raw.is_finite() {
                r_raw as f64
            } else {
                engaged = true;
                0.0
            };
            let peak = l.abs().max(r.abs());
            let g = self.update_envelope(peak);
            if g < 1.0 {
                engaged = true;
                left[i] = (l * g) as f32;
                right[i] = (r * g) as f32;
            } else if !l_raw.is_finite() || !r_raw.is_finite() {
                left[i] = l as f32;
                right[i] = r as f32;
            }
        }
        engaged
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::TAU;

    #[test]
    fn limiter_caps_3x_overdrive_cleanly_below_1_0() {
        let sr = 48_000.0_f32;
        let mut limiter = PeakLimiter::new(sr);
        let frames = 4800;
        let mut left: Vec<f32> = (0..frames)
            .map(|i| 3.0 * (TAU * 440.0 * i as f32 / sr).sin())
            .collect();
        let mut right: Vec<f32> = (0..frames)
            .map(|i| 3.0 * (TAU * 660.0 * i as f32 / sr).cos())
            .collect();

        let engaged = limiter.process_planar_stereo(&mut left, &mut right);
        assert!(engaged);

        let max_peak = left
            .iter()
            .chain(right.iter())
            .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        assert!(
            max_peak <= LIMITER_CEILING + 1e-5 && max_peak < 1.0,
            "expected peak <= {LIMITER_CEILING}, got {max_peak}"
        );
        assert!(
            max_peak > 0.90,
            "limiter over-attenuated signal too far: max_peak={max_peak}"
        );
    }

    #[test]
    fn limiter_is_bit_exact_transparent_below_knee() {
        let mut limiter = PeakLimiter::new(48_000.0);
        let orig = [0.0_f32, 0.25, -0.5, 0.85, -0.89];
        let mut left = orig;
        let mut right = orig;
        let engaged = limiter.process_planar_stereo(&mut left, &mut right);
        assert!(!engaged);
        assert_eq!(left, orig);
        assert_eq!(right, orig);
    }

    #[test]
    fn limiter_releases_smoothly_over_100ms() {
        let sr = 48_000.0_f32;
        let mut limiter = PeakLimiter::new(sr);
        let _ = limiter.process_stereo_sample(3.0, 3.0);
        let attacked_gain = limiter.current_gain();
        assert!(attacked_gain < 0.35);

        // Feed 100 ms of silence -> gain should recover ~(1 - 1/e) = 63.2% of the way to 1.0
        for _ in 0..4800 {
            let _ = limiter.process_stereo_sample(0.0, 0.0);
        }
        let after_100ms = limiter.current_gain();
        let expected = attacked_gain + (1.0 - attacked_gain) * (1.0 - (-1.0_f32).exp());
        assert!(
            (after_100ms - expected).abs() < 0.02,
            "expected ~{expected} after 100ms release, got {after_100ms}"
        );
    }

    #[test]
    fn limiter_sanitizes_nan_and_inf() {
        let mut limiter = PeakLimiter::new(48_000.0);
        let mut buf = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.5];
        limiter.process_interleaved(&mut buf, 2);
        for &s in &buf {
            assert!(s.is_finite() && s.abs() <= LIMITER_CEILING + 1e-5);
        }
    }
}
