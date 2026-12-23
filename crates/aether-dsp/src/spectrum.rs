//! Real-FFT spectrum analyzer and 5-band audio energy extractor powered by `realfft`.
//!
//! Uses a precomputed Hann window, coherent gain normalization, logarithmic bar binning
//! for 32/64-bar UI visualizers, and perceptual audio energy bands for driving WebGL2 Swirl.

use core::f32::consts::TAU;
use std::sync::Arc;

use realfft::{num_complex::Complex, RealFftPlanner, RealToComplex};

const MIN_FFT_SIZE: usize = 64;
const MAX_FFT_SIZE: usize = 16_384;
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
const MIN_DISPLAY_DB: f32 = -72.0;
const ENERGY_FLOOR_DB: f32 = -60.0;

/// Perceptual frequency-band energy snapshot (all values normalized in `[0.0, 1.0]`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct BandEnergies {
    /// 20–80 Hz sub-bass energy.
    pub sub_bass: f32,
    /// 80–250 Hz bass energy.
    pub bass: f32,
    /// 250–2,000 Hz midrange energy.
    pub mid: f32,
    /// 2,000–6,000 Hz upper-mid / vocal presence energy.
    pub high_mid: f32,
    /// 6,000–16,000 Hz treble / air energy.
    pub treble: f32,
    /// Combined 2,000–16,000 Hz high-frequency energy (used in §5.2 5-slot array).
    pub high_combined: f32,
    /// Time-domain RMS level clamped to `[0.0, 1.0]`.
    pub rms: f32,
}

/// Complete one-shot FFT analysis result.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct SpectrumAnalysis {
    pub bars: Vec<f32>,
    /// Five normalized frequency energy bands `[subBass, bass, mid, highMid, treble]`.
    pub band_energies: [f32; 5],
    pub energies: BandEnergies,
    pub peak_freq_hz: f32,
    pub peak_bin: usize,
}

/// Stateful, zero-allocation-per-frame real-FFT spectrum & audio energy analyzer.
pub struct SpectrumAnalyzer {
    fft_size: usize,
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    time_buf: Vec<f32>,
    freq_buf: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    magnitudes: Vec<f32>,
}

impl SpectrumAnalyzer {
    /// Creates a new real-FFT spectrum analyzer for `fft_size` (rounded to a power of 2 in
    /// `[64, 16384]`) at `sample_rate` Hz.
    pub fn new(fft_size: usize, sample_rate: f32) -> Self {
        let clamped = fft_size.clamp(MIN_FFT_SIZE, MAX_FFT_SIZE);
        let n = if clamped.is_power_of_two() {
            clamped
        } else {
            clamped.next_power_of_two().min(MAX_FFT_SIZE)
        };
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            DEFAULT_SAMPLE_RATE
        };

        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(n);
        let scratch_len = fft.get_scratch_len();
        let bins = n / 2 + 1;

        let denom = (n - 1) as f32;
        let window: Vec<f32> = (0..n)
            .map(|i| 0.5 * (1.0 - (TAU * i as f32 / denom).cos()))
            .collect();

        Self {
            fft_size: n,
            sample_rate: sr,
            fft,
            window,
            time_buf: vec![0.0; n],
            freq_buf: vec![Complex::new(0.0, 0.0); bins],
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            magnitudes: vec![0.0; bins],
        }
    }

    /// Returns the FFT size in samples.
    #[inline]
    pub fn fft_size(&self) -> usize {
        self.fft_size
    }

    /// Returns the configured sample rate in Hz.
    #[inline]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Updates the sample rate used for frequency-to-bin mapping.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if sample_rate.is_finite() && sample_rate > 0.0 {
            self.sample_rate = sample_rate.clamp(8_000.0, 384_000.0);
        }
    }

    /// Runs windowed real-FFT into `self.magnitudes` and returns time-domain RMS.
    fn run_fft(&mut self, time_domain: &[f32]) -> f32 {
        let n = self.fft_size;
        let copy_len = time_domain.len().min(n);
        // Use the most recent `n` samples if caller passes a longer buffer.
        let offset = time_domain.len().saturating_sub(n);

        let mut sum_sq = 0.0_f64;
        for i in 0..copy_len {
            let s = time_domain[offset + i];
            let clean = if s.is_finite() { s } else { 0.0 };
            sum_sq += (clean as f64) * (clean as f64);
            self.time_buf[i] = clean * self.window[i];
        }
        for i in copy_len..n {
            self.time_buf[i] = 0.0;
        }

        let _ = self
            .fft
            .process_with_scratch(&mut self.time_buf, &mut self.freq_buf, &mut self.scratch);

        // Coherent gain of Hann window is 0.5; multiply single-sided bins by 4/N (DC/Nyquist by 2/N).
        let scale = 4.0 / (n as f32);
        let edge_scale = 2.0 / (n as f32);
        let last = self.magnitudes.len() - 1;

        for (i, c) in self.freq_buf.iter().enumerate() {
            let mag = c.norm();
            let s = if i == 0 || i == last {
                edge_scale
            } else {
                scale
            };
            self.magnitudes[i] = if mag.is_finite() { mag * s } else { 0.0 };
        }

        if copy_len == 0 {
            0.0
        } else {
            ((sum_sq / copy_len as f64).sqrt() as f32).clamp(0.0, 1.0)
        }
    }

    /// Computes `num_bars` logarithmically spaced normalized bar heights in `[0.0, 1.0]`
    /// (covering `-72 dB .. 0 dB` across `20 Hz .. min(20 kHz, Nyquist)`).
    pub fn compute_bars(&mut self, time_domain: &[f32], num_bars: usize) -> Vec<f32> {
        let bars = num_bars.clamp(1, 256);
        self.run_fft(time_domain);
        self.bars_from_current_magnitudes(bars)
    }

    fn bars_from_current_magnitudes(&self, num_bars: usize) -> Vec<f32> {
        let f_min = 20.0_f64;
        let f_max = (20_000.0_f64).min((self.sample_rate as f64) * 0.5).max(100.0);
        let ratio = f_max / f_min;
        let bin_hz = (self.sample_rate as f64) / (self.fft_size as f64);
        let max_bin = self.magnitudes.len() - 1;

        let mut out = Vec::with_capacity(num_bars);
        for i in 0..num_bars {
            let f_lo = f_min * ratio.powf(i as f64 / num_bars as f64);
            let f_hi = f_min * ratio.powf((i + 1) as f64 / num_bars as f64);
            let b_lo = (f_lo / bin_hz).clamp(0.0, max_bin as f64);
            let b_hi = (f_hi / bin_hz).clamp(0.0, max_bin as f64);

            let mag = if b_hi - b_lo < 1.0 {
                let mid = 0.5 * (b_lo + b_hi);
                let idx = (mid.floor() as usize).min(max_bin);
                let next = (idx + 1).min(max_bin);
                let frac = (mid - idx as f64) as f32;
                self.magnitudes[idx] * (1.0 - frac) + self.magnitudes[next] * frac
            } else {
                let start = (b_lo.floor() as usize).min(max_bin);
                let end = (b_hi.ceil() as usize).min(max_bin);
                let mut sum_sq = 0.0_f32;
                let mut peak = 0.0_f32;
                let count = (end - start + 1).max(1) as f32;
                for &m in &self.magnitudes[start..=end] {
                    sum_sq += m * m;
                    if m > peak {
                        peak = m;
                    }
                }
                let rms = (sum_sq / count).sqrt();
                // Blend RMS and peak for responsive yet smooth musical visualizers
                0.65 * rms + 0.35 * peak
            };

            let norm = if mag <= 1e-6 {
                0.0
            } else {
                let db = 20.0 * mag.log10();
                ((db - MIN_DISPLAY_DB) / (-MIN_DISPLAY_DB)).clamp(0.0, 1.0)
            };
            out.push(norm);
        }
        out
    }

    fn band_energy(&self, low_hz: f32, high_hz: f32) -> f32 {
        let bin_hz = self.sample_rate / self.fft_size as f32;
        let max_bin = self.magnitudes.len() - 1;
        let start = ((low_hz / bin_hz).floor() as usize).clamp(1, max_bin);
        let end = ((high_hz / bin_hz).ceil() as usize).clamp(start, max_bin);

        let mut energy_sq = 0.0_f32;
        for &m in &self.magnitudes[start..=end] {
            energy_sq += m * m;
        }
        // RMS amplitude across the band (normalized by sqrt(count) and boosted softly for broadband signals)
        let count = (end - start + 1) as f32;
        let band_amp = (energy_sq / count.sqrt()).sqrt();
        if band_amp <= 1e-6 {
            0.0
        } else {
            let db = 20.0 * band_amp.log10();
            ((db - ENERGY_FLOOR_DB) / (-ENERGY_FLOOR_DB)).clamp(0.0, 1.0)
        }
    }

    /// Computes structured perceptual energy bands from `time_domain`.
    pub fn compute_energies(&mut self, time_domain: &[f32]) -> BandEnergies {
        let rms = self.run_fft(time_domain);
        self.energies_from_current_magnitudes(rms)
    }

    fn energies_from_current_magnitudes(&self, rms: f32) -> BandEnergies {
        BandEnergies {
            sub_bass: self.band_energy(20.0, 80.0),
            bass: self.band_energy(80.0, 250.0),
            mid: self.band_energy(250.0, 2_000.0),
            high_mid: self.band_energy(2_000.0, 6_000.0),
            treble: self.band_energy(6_000.0, 16_000.0),
            high_combined: self.band_energy(2_000.0, 16_000.0),
            rms,
        }
    }

    /// Returns the §5.2 5-element array `[subBass (20-80Hz), bass (80-250Hz), mid (250-2kHz), treble (2k-16kHz), rms]`
    /// each normalized to `[0.0, 1.0]`.
    pub fn compute_band_energies_spec(&mut self, time_domain: &[f32]) -> [f32; 5] {
        let e = self.compute_energies(time_domain);
        [e.sub_bass, e.bass, e.mid, e.high_combined, e.rms]
    }

    /// Returns the 5-band frequency energy array `[subBass, bass, mid, highMid, treble]`
    /// each normalized to `[0.0, 1.0]`.
    pub fn compute_five_band_energies(&mut self, time_domain: &[f32]) -> [f32; 5] {
        let e = self.compute_energies(time_domain);
        [e.sub_bass, e.bass, e.mid, e.high_mid, e.treble]
    }

    /// Detects the dominant spectral peak bin and parabolically interpolated frequency in Hz.
    pub fn detect_peak(&mut self, time_domain: &[f32]) -> (usize, f32) {
        self.run_fft(time_domain);
        self.peak_from_current_magnitudes()
    }

    fn peak_from_current_magnitudes(&self) -> (usize, f32) {
        let mut peak_bin = 1usize;
        let mut peak_mag = 0.0_f32;
        for (i, &m) in self.magnitudes.iter().enumerate().skip(1) {
            if m > peak_mag {
                peak_mag = m;
                peak_bin = i;
            }
        }
        if peak_mag <= 1e-9 {
            return (0, 0.0);
        }

        // Quadratic log-magnitude interpolation for sub-bin accuracy
        let bin_hz = self.sample_rate / self.fft_size as f32;
        let refined_bin = if peak_bin > 1 && peak_bin + 1 < self.magnitudes.len() {
            let y0 = self.magnitudes[peak_bin - 1].max(1e-12).ln();
            let y1 = self.magnitudes[peak_bin].max(1e-12).ln();
            let y2 = self.magnitudes[peak_bin + 1].max(1e-12).ln();
            let denom = y0 - 2.0 * y1 + y2;
            if denom.abs() > 1e-12 {
                let delta = 0.5 * (y0 - y2) / denom;
                peak_bin as f32 + delta.clamp(-0.5, 0.5)
            } else {
                peak_bin as f32
            }
        } else {
            peak_bin as f32
        };

        (peak_bin, refined_bin * bin_hz)
    }

    /// Runs a single FFT pass and returns bars, 5-band energies, RMS, and peak frequency.
    pub fn analyze(&mut self, time_domain: &[f32], num_bars: usize) -> SpectrumAnalysis {
        let bars_count = num_bars.clamp(1, 256);
        let rms = self.run_fft(time_domain);
        let bars = self.bars_from_current_magnitudes(bars_count);
        let energies = self.energies_from_current_magnitudes(rms);
        let (peak_bin, peak_freq_hz) = self.peak_from_current_magnitudes();

        SpectrumAnalysis {
            bars,
            band_energies: [
                energies.sub_bass,
                energies.bass,
                energies.mid,
                energies.high_mid,
                energies.treble,
            ],
            energies,
            peak_freq_hz,
            peak_bin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_exact_440hz_peak_bin() {
        let sr = 48_000.0_f32;
        let n = 2048;
        let mut analyzer = SpectrumAnalyzer::new(n, sr);
        let signal: Vec<f32> = (0..n)
            .map(|i| (TAU * 440.0 * i as f32 / sr).sin())
            .collect();

        let (peak_bin, peak_freq) = analyzer.detect_peak(&signal);
        let expected_bin = (440.0 * n as f32 / sr).round() as usize; // 19 (445.3 Hz)
        assert_eq!(
            peak_bin, expected_bin,
            "expected peak bin {expected_bin}, got {peak_bin}"
        );
        assert!(
            (peak_freq - 440.0).abs() < 1.5,
            "expected interpolated peak ~440 Hz, got {peak_freq} Hz"
        );
    }

    #[test]
    fn spectrum_bars_and_band_energies_isolate_frequency_regions() {
        let sr = 48_000.0_f32;
        let n = 2048;
        let mut analyzer = SpectrumAnalyzer::new(n, sr);

        // 60 Hz sub-bass tone
        let sub_sig: Vec<f32> = (0..n)
            .map(|i| 0.8 * (TAU * 60.0 * i as f32 / sr).sin())
            .collect();
        let sub_res = analyzer.analyze(&sub_sig, 32);
        assert_eq!(sub_res.bars.len(), 32);
        assert!(
            sub_res.energies.sub_bass > 0.7 && sub_res.energies.sub_bass > sub_res.energies.treble + 0.5,
            "60 Hz tone should dominate sub_bass: {:?}",
            sub_res.energies
        );

        // 10 kHz treble tone
        let hi_sig: Vec<f32> = (0..n)
            .map(|i| 0.8 * (TAU * 10_000.0 * i as f32 / sr).sin())
            .collect();
        let hi_res = analyzer.analyze(&hi_sig, 64);
        assert_eq!(hi_res.bars.len(), 64);
        assert!(
            hi_res.energies.treble > 0.7 && hi_res.energies.treble > hi_res.energies.sub_bass + 0.5,
            "10 kHz tone should dominate treble: {:?}",
            hi_res.energies
        );

        // Silence produces zeros
        let silence = vec![0.0_f32; n];
        let silent_res = analyzer.analyze(&silence, 32);
        assert!(silent_res.bars.iter().all(|&b| b == 0.0));
        assert_eq!(silent_res.energies.rms, 0.0);
    }
}
