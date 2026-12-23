//! WebAssembly bindings exposing `aether-dsp` to `web/src/wasm/`.
//!
//! Exports every symbol defined in ARCHITECTURE_SPEC §5.2 plus high-level
//! convenience APIs (`AetherDspEngine`, `compute_eq_response_db`, `get_eq_presets`,
//! `analyze_fft_spectrum`, `compute_crossfade_gains`, `init_panic_hook`,
//! `aether_dsp_version`).

use std::sync::Once;

use aether_dsp::{
    compute_crossfade_filter_cutoffs as dsp_crossfade_cutoffs,
    compute_crossfade_gains as dsp_crossfade_gains, compute_eq_preamp_db,
    compute_eq_response_at_frequencies as dsp_eq_response_at_freqs,
    compute_eq_response_db as dsp_eq_response_db, eq_band_frequencies as dsp_eq_band_frequencies,
    eq_frequency_grid as dsp_eq_frequency_grid, eq_preset_bands as dsp_eq_preset_bands,
    eq_presets as dsp_eq_presets, eq_tone_to_bands as dsp_eq_tone_to_bands,
    extract_swirl_palette as dsp_extract_swirl_palette, CrossfadeCurve, Equalizer,
    SpectrumAnalyzer, TransitionFilter, TRANSITION_OFF_HZ, TRANSITION_OPEN_HZ, VERSION,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r##"
export interface RimColors {
  topLeft: string;
  middle: string;
  bottomRight: string;
}

export interface SwirlPalette {
  /** 4 harmonious vibrant/dominant hex colors for the 4 WebGL2 Swirl blobs, ordered primary -> deep shadow */
  swirlColors: [string, string, string, string];
  /** Flat 12-float RGB array [r0,g0,b0, r1,g1,b1, r2,g2,b2, r3,g3,b3] in [0..1] ready for gl.uniform3fv */
  swirlRgb: number[];
  /** Contrast-checked accent color for dark and light surfaces */
  accentDark: string;
  accentLight: string;
  /** Tinted page background & bottom-edge blur wash */
  backgroundDark: string;
  backgroundLight: string;
  washDark: string;
  washLight: string;
  /** Pale artwork-tinted secondary text color for Now Playing (or "#FFFFFF" for neutral covers) */
  playerTextTint: string;
  /** Top 10% band WCAG linear relative luminance in [0.0, 1.0] for status bar scrim */
  topLuminance: number;
  /** Lifted corner rim highlight colors for cover frame */
  rim: RimColors;
}

export interface EqPresetInfo {
  id: string;
  name: string;
  gains: number[];
}

export interface BandEnergies {
  subBass: number;
  bass: number;
  mid: number;
  highMid: number;
  treble: number;
  highCombined: number;
  rms: number;
}

export interface SpectrumAnalysisResult {
  bars: number[];
  bandEnergies: [number, number, number, number, number];
  energies: BandEnergies;
  peakFreqHz: number;
  peakBin: number;
}
"##;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(msg: &str);
}

static PANIC_HOOK_ONCE: Once = Once::new();

/// Installs a lightweight panic hook that forwards Rust panics to `console.error`.
#[wasm_bindgen]
pub fn init_panic_hook() {
    PANIC_HOOK_ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            error(&format!("[aether-wasm panic] {info}"));
        }));
    });
}

/// Returns the `aether-dsp` / `aether-wasm` semantic version string.
#[wasm_bindgen]
pub fn aether_dsp_version() -> String {
    VERSION.to_string()
}

/// Returns the 10 canonical band center frequencies in Hz:
/// `[32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]`.
#[wasm_bindgen]
pub fn eq_band_frequencies() -> Vec<f32> {
    dsp_eq_band_frequencies().to_vec()
}

/// Returns `num_points` log-spaced frequencies from 20 Hz to 20,000 Hz.
#[wasm_bindgen]
pub fn eq_frequency_grid(num_points: usize) -> Vec<f32> {
    dsp_eq_frequency_grid(num_points)
}

/// Evaluates exact summed 10-band SVF magnitude response in dB at `num_points`
/// log-spaced frequencies (20 Hz..20 kHz), excluding preamp.
#[wasm_bindgen]
pub fn eq_frequency_response(
    gains_db: &[f32],
    qs: &[f32],
    sample_rate: f32,
    num_points: usize,
) -> Vec<f32> {
    dsp_eq_response_db(gains_db, qs, sample_rate, num_points)
}

/// Alias for [`eq_frequency_response`] for ergonomic SVG curve plotting.
#[wasm_bindgen]
pub fn compute_eq_response_db(
    gains_db: &[f32],
    qs: &[f32],
    sample_rate: f32,
    num_points: usize,
) -> Vec<f32> {
    dsp_eq_response_db(gains_db, qs, sample_rate, num_points)
}

/// Evaluates exact summed 10-band SVF magnitude response in dB at custom `freqs_hz`.
#[wasm_bindgen]
pub fn compute_eq_response_at_frequencies(
    gains_db: &[f32],
    qs: &[f32],
    sample_rate: f32,
    freqs_hz: &[f32],
) -> Vec<f32> {
    dsp_eq_response_at_freqs(gains_db, qs, sample_rate, freqs_hz)
}

/// Returns recommended auto-preamp attenuation in dB (`<= 0.0`) for the given 10-band gains.
#[wasm_bindgen]
pub fn eq_compute_preamp_db(gains_db: &[f32], qs: &[f32]) -> f32 {
    compute_eq_preamp_db(gains_db, qs)
}

/// Returns `Float32Array(10)` gains for a named preset (`"flat"`, `"bass_boost"`, `"vocal"`, etc.).
#[wasm_bindgen]
pub fn eq_preset_bands(preset_name: &str) -> Vec<f32> {
    dsp_eq_preset_bands(preset_name).to_vec()
}

/// Returns all built-in studio EQ presets (`{ id, name, gains }[]`).
#[wasm_bindgen(unchecked_return_type = "EqPresetInfo[]")]
pub fn get_eq_presets() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(dsp_eq_presets())
        .map_err(|e| JsValue::from_str(&format!("failed to serialize EQ presets: {e}")))
}

/// Maps Tone Pad coordinates (`x` in `-5..5`, `y` in `-5..5`, `focused`) into `Float32Array(10)` gains.
#[wasm_bindgen]
pub fn eq_tone_to_bands(x: f32, y: f32, focused: bool) -> Vec<f32> {
    dsp_eq_tone_to_bands(x, y, focused).to_vec()
}

/// Computes crossfade gains `[gainOut, gainIn]` for `progress` in `[0.0, 1.0]`
/// and curve `mode` (`"equal_power"`, `"harmonic"`, `"linear"`, `"dj_overlap"`).
#[wasm_bindgen]
pub fn compute_crossfade_gains(progress: f32, mode: &str) -> Vec<f32> {
    let curve = CrossfadeCurve::from_name(mode);
    let (g_out, g_in) = dsp_crossfade_gains(progress, curve);
    vec![g_out, g_in]
}

/// Computes DJ-style bass-swap filter cutoffs `[outLowHz, outHighHz, inLowHz, inHighHz]`
/// for transition `progress` in `[0.0, 1.0]`.
#[wasm_bindgen]
pub fn compute_crossfade_filter_cutoffs(progress: f32) -> Vec<f32> {
    let (ol, oh, il, ih) = dsp_crossfade_cutoffs(progress);
    vec![ol, oh, il, ih]
}

/// Extracts a perceptual OKLCH [`SwirlPalette`] from raw RGBA8 pixels
/// (e.g. `64x64` or `128x128` Canvas `ImageData.data`).
#[wasm_bindgen(unchecked_return_type = "SwirlPalette")]
pub fn extract_swirl_palette(rgba: &[u8], width: u32, height: u32) -> Result<JsValue, JsValue> {
    let palette = dsp_extract_swirl_palette(rgba, width, height);
    serde_wasm_bindgen::to_value(&palette)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize SwirlPalette: {e}")))
}

/// One-shot FFT spectrum and 5-band audio energy analysis.
#[wasm_bindgen(unchecked_return_type = "SpectrumAnalysisResult")]
pub fn analyze_fft_spectrum(
    time_domain: &[f32],
    sample_rate: f32,
    num_bars: usize,
) -> Result<JsValue, JsValue> {
    let fft_size = if time_domain.len() >= 2048 {
        2048
    } else if time_domain.len() >= 1024 {
        1024
    } else if time_domain.len() >= 512 {
        512
    } else if time_domain.len() >= 256 {
        256
    } else {
        128
    };
    let mut analyzer = SpectrumAnalyzer::new(fft_size, sample_rate);
    let analysis = analyzer.analyze(time_domain, num_bars);
    serde_wasm_bindgen::to_value(&analysis)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize SpectrumAnalysis: {e}")))
}

/// Stateful real-time 10-band SVF Equalizer + Peak Limiter (usable in AudioWorklet or offline PCM).
#[wasm_bindgen]
pub struct WasmEqualizer {
    inner: Equalizer,
}

#[wasm_bindgen]
impl WasmEqualizer {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            inner: Equalizer::new(sample_rate, channels),
        }
    }

    /// Updates target gains (len 10), optional qs (len 0 or 10), stereo balance (`-1..1`), and enabled flag.
    pub fn set_parameters(&mut self, gains_db: &[f32], qs: &[f32], balance: f32, enabled: bool) {
        self.inner.set_parameters(gains_db, qs, balance, enabled);
    }

    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        self.inner.set_limiter_enabled(enabled);
    }

    pub fn set_auto_preamp(&mut self, enabled: bool) {
        self.inner.set_auto_preamp(enabled);
    }

    pub fn set_manual_preamp_db(&mut self, preamp_db: f32) {
        self.inner.set_manual_preamp_db(preamp_db);
    }

    pub fn snap_to_targets(&mut self) {
        self.inner.snap_to_targets();
    }

    pub fn preamp_db(&self) -> f32 {
        self.inner.preamp_db()
    }

    /// Processes interleaved Float32 samples in place. Returns true if audio was shaped (false = flat bypass).
    pub fn process_interleaved(&mut self, samples: &mut [f32]) -> bool {
        self.inner.process_interleaved(samples)
    }

    /// Processes planar stereo Float32 slices in place (matches Web Audio AudioWorklet 128-sample blocks).
    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) -> bool {
        self.inner.process_planar_stereo(left, right)
    }

    pub fn flush(&mut self) {
        self.inner.flush();
    }
}

/// Stateful 24 dB/oct Butterworth SVF Transition Filter for DJ-style crossfade sweeps.
#[wasm_bindgen]
pub struct WasmTransitionFilter {
    inner: TransitionFilter,
}

#[wasm_bindgen]
impl WasmTransitionFilter {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            inner: TransitionFilter::new(sample_rate, channels),
        }
    }

    pub fn process_planar_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        low_hz: f32,
        high_hz: f32,
    ) {
        self.inner
            .process_planar_stereo(left, right, low_hz, high_hz);
    }

    pub fn process_interleaved(&mut self, samples: &mut [f32], low_hz: f32, high_hz: f32) {
        self.inner.process_interleaved(samples, low_hz, high_hz);
    }

    pub fn flush(&mut self, low_hz: f32, high_hz: f32) {
        self.inner.flush(low_hz, high_hz);
    }
}

/// Real-FFT spectrum & energy extractor for visualizers and audio-reactive Swirl.
#[wasm_bindgen]
pub struct WasmSpectrumAnalyzer {
    inner: SpectrumAnalyzer,
}

#[wasm_bindgen]
impl WasmSpectrumAnalyzer {
    #[wasm_bindgen(constructor)]
    pub fn new(fft_size: usize) -> Self {
        Self {
            inner: SpectrumAnalyzer::new(fft_size, 48_000.0),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.inner.set_sample_rate(sample_rate);
    }

    /// Takes time-domain mono Float32 samples (length >= fft_size), applies Hann window + realfft,
    /// returns `num_bars` log-spaced normalized bar heights in `[0.0, 1.0]` (`-72 dB..0 dB`).
    pub fn compute_bars(&mut self, time_domain: &[f32], num_bars: usize) -> Vec<f32> {
        self.inner.compute_bars(time_domain, num_bars)
    }

    /// Returns `Float32Array(5)`: `[subBass (20-80Hz), bass (80-250Hz), mid (250-2kHz), treble (2k-16kHz), rms]`
    /// each normalized to `[0.0, 1.0]`.
    pub fn compute_band_energies(&mut self, time_domain: &[f32]) -> Vec<f32> {
        self.inner.compute_band_energies_spec(time_domain).to_vec()
    }

    /// Returns `Float32Array(5)`: `[subBass, bass, mid, highMid, treble]` each normalized to `[0.0, 1.0]`.
    pub fn compute_five_band_energies(&mut self, time_domain: &[f32]) -> Vec<f32> {
        self.inner.compute_five_band_energies(time_domain).to_vec()
    }

    /// Detects the dominant spectral peak frequency in Hz (parabolically refined).
    pub fn detect_peak_freq_hz(&mut self, time_domain: &[f32]) -> f32 {
        self.inner.detect_peak(time_domain).1
    }
}

/// Unified high-level Aether DSP Engine combining the 10-band SVF Equalizer,
/// Peak Limiter, 24 dB/oct Transition Filter, and Real-FFT Spectrum Analyzer.
#[wasm_bindgen]
pub struct AetherDspEngine {
    eq: Equalizer,
    transition: TransitionFilter,
    spectrum: SpectrumAnalyzer,
    low_hz: f32,
    high_hz: f32,
}

#[wasm_bindgen]
impl AetherDspEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            eq: Equalizer::new(sample_rate, channels),
            transition: TransitionFilter::new(sample_rate, channels),
            spectrum: SpectrumAnalyzer::new(2048, sample_rate),
            low_hz: TRANSITION_OPEN_HZ,
            high_hz: TRANSITION_OFF_HZ,
        }
    }

    pub fn set_eq_parameters(
        &mut self,
        gains_db: &[f32],
        qs: &[f32],
        balance: f32,
        enabled: bool,
    ) {
        self.eq.set_parameters(gains_db, qs, balance, enabled);
    }

    pub fn set_eq_bands(&mut self, gains_db: &[f32], enabled: bool) {
        self.eq.set_parameters(gains_db, &[], 0.0, enabled);
    }

    pub fn apply_preset(&mut self, preset_name: &str, enabled: bool) -> Vec<f32> {
        let bands = dsp_eq_preset_bands(preset_name);
        self.eq.set_parameters(&bands, &[], 0.0, enabled);
        bands.to_vec()
    }

    pub fn set_tone_pad(&mut self, x: f32, y: f32, focused: bool, enabled: bool) -> Vec<f32> {
        let bands = dsp_eq_tone_to_bands(x, y, focused);
        self.eq.set_parameters(&bands, &[], 0.0, enabled);
        bands.to_vec()
    }

    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        self.eq.set_limiter_enabled(enabled);
    }

    pub fn set_auto_preamp(&mut self, enabled: bool) {
        self.eq.set_auto_preamp(enabled);
    }

    pub fn set_manual_preamp_db(&mut self, preamp_db: f32) {
        self.eq.set_manual_preamp_db(preamp_db);
    }

    pub fn set_transition_cutoffs(&mut self, low_hz: f32, high_hz: f32) {
        self.low_hz = low_hz;
        self.high_hz = high_hz;
    }

    pub fn preamp_db(&self) -> f32 {
        self.eq.preamp_db()
    }

    pub fn process_interleaved(&mut self, samples: &mut [f32]) -> bool {
        let shaped = self.eq.process_interleaved(samples);
        if self.low_hz < TRANSITION_OPEN_HZ - 1.0 || self.high_hz > TRANSITION_OFF_HZ + 0.5 {
            self.transition
                .process_interleaved(samples, self.low_hz, self.high_hz);
            return true;
        }
        shaped
    }

    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) -> bool {
        let shaped = self.eq.process_planar_stereo(left, right);
        if self.low_hz < TRANSITION_OPEN_HZ - 1.0 || self.high_hz > TRANSITION_OFF_HZ + 0.5 {
            self.transition
                .process_planar_stereo(left, right, self.low_hz, self.high_hz);
            return true;
        }
        shaped
    }

    pub fn compute_spectrum_bars(&mut self, time_domain: &[f32], num_bars: usize) -> Vec<f32> {
        self.spectrum.compute_bars(time_domain, num_bars)
    }

    pub fn compute_band_energies(&mut self, time_domain: &[f32]) -> Vec<f32> {
        self.spectrum
            .compute_band_energies_spec(time_domain)
            .to_vec()
    }

    pub fn compute_five_band_energies(&mut self, time_domain: &[f32]) -> Vec<f32> {
        self.spectrum
            .compute_five_band_energies(time_domain)
            .to_vec()
    }

    pub fn flush(&mut self) {
        self.eq.flush();
        self.transition.flush(self.low_hz, self.high_hz);
    }

    pub fn reset(&mut self) {
        self.low_hz = TRANSITION_OPEN_HZ;
        self.high_hz = TRANSITION_OFF_HZ;
        self.eq.set_parameters(&[0.0; 10], &[], 0.0, false);
        self.eq.flush();
        self.transition.flush(self.low_hz, self.high_hz);
    }
}
