//! Trait definitions for accent-shaping processors.
//!
//! Real accent-conversion backends (ONNX, GGML, native DSP) implement
//! [`AccentProcessor`] and are hot-swapped into [`crate::audio::voice_modulation::VoiceModulator`].

use anyhow::Result;

use super::config::AccentProfile;

/// Runtime context passed into every `process_chunk` call.
///
/// Kept intentionally small; extend as new backends require conditioning
/// inputs (e.g., prosody hints, speaker embeddings).
#[derive(Debug, Clone)]
pub struct ProcessingContext {
    /// Monotonic chunk id from the pipeline (useful for debugging).
    pub chunk_id: u64,
    /// User-configured strength, 0.0..=1.0. Backends may ignore.
    pub strength: f32,
}

impl Default for ProcessingContext {
    fn default() -> Self {
        Self { chunk_id: 0, strength: 0.5 }
    }
}

/// Contract every accent-shaping backend must satisfy.
///
/// Implementations are expected to be causal and streaming-friendly so they
/// can drop into the mic branch of the audio pipeline without adding
/// meaningful latency.
///
/// The `Send + Sync` bound is required because [`crate::audio::voice_modulation::VoiceModulator`]
/// is shared across the Tauri command threadpool and the async pipeline task.
pub trait AccentProcessor: Send + Sync {
    /// Stable human-readable name used in logs and UI.
    fn name(&self) -> &'static str;

    /// Which profile this processor implements.
    fn profile(&self) -> AccentProfile;

    /// Expected typical per-chunk latency in milliseconds. Used by the UI to
    /// show budgeting information and by the manager to preemptively bypass
    /// obviously-too-slow backends before enabling.
    fn expected_latency_ms(&self) -> u32;

    /// Whether the backend is fully initialized and safe to run.
    ///
    /// Returning `false` causes [`crate::audio::voice_modulation::VoiceModulator`]
    /// to fall through to raw audio. This is how "model not yet available"
    /// is surfaced without failing recordings.
    fn is_ready(&self) -> bool;

    /// Transform one chunk of mono `f32` samples. Must be causal.
    ///
    /// On error, the caller falls back to the raw input, so implementations
    /// should return `Err` rather than panic when they cannot proceed.
    fn process_chunk(
        &mut self,
        input: &[f32],
        sample_rate: u32,
        ctx: &ProcessingContext,
    ) -> Result<Vec<f32>>;

    /// Called on stream boundaries (start/stop of recording, profile swap).
    /// Backends should discard internal state that would leak across streams.
    fn reset(&mut self) {}
}
