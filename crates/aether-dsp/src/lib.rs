//! Pure-Rust DSP engine and perceptual OKLCH artwork palette extractor for Aether.
//!
//! Zero JNI or OS dependencies — compiles cleanly on Windows/Linux/macOS,
//! `wasm32-unknown-unknown`, and `aarch64-linux-android`.

pub mod equalizer;
pub mod limiter;
pub mod palette;
pub mod spectrum;
pub mod transition;

pub use equalizer::{
    compute_eq_preamp_db, compute_eq_response_at_frequencies, compute_eq_response_db,
    eq_band_frequencies, eq_default_qs, eq_frequency_grid, eq_preset_bands, eq_presets,
    eq_tone_to_bands, Equalizer, EqPreset, FilterKind, EQ_BAND_COUNT, EQ_BAND_FREQUENCIES,
    EQ_DEFAULT_QS, EQ_GAIN_MAX_DB, EQ_GAIN_MIN_DB,
};
pub use limiter::{PeakLimiter, LIMITER_CEILING, LIMITER_KNEE_START, LIMITER_RELEASE_SECONDS};
pub use palette::{extract_swirl_palette, RimColors, SwirlPalette};
pub use spectrum::{BandEnergies, SpectrumAnalysis, SpectrumAnalyzer};
pub use transition::{
    compute_crossfade_filter_cutoffs, compute_crossfade_gains, equal_power_gains, CrossfadeCurve,
    TransitionFilter, TransitionFilterKind, TRANSITION_OFF_HZ, TRANSITION_OPEN_HZ,
};

/// Crate version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
