//! Future hook for loading accent-conversion models (ONNX / GGML / native).
//!
//! This module is **intentionally inert**. It exists so the pipeline, config,
//! and UI can be built now against a stable API. Real model loading will be
//! introduced behind Cargo features (`accent-onnx`, `accent-ggml`) and must
//! satisfy:
//!
//! 1. **Local-only.** No network fetches at runtime; models must be user-provided
//!    or shipped as optional bundles the same way Whisper models are today.
//! 2. **Streaming/causal.** Fixed-frame (e.g., 20 ms) inference with a
//!    declared, bounded lookahead.
//! 3. **Fail-safe.** Any load or inference failure must surface as
//!    `is_ready() == false` on the corresponding [`crate::audio::voice_modulation::processor::AccentProcessor`]
//!    so the pipeline auto-bypasses.

use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};

/// Sub-trait for concrete accent-model backends. Not yet used at runtime;
/// documented here so future PRs have a clear shape to fill in.
pub trait AccentModelBackend: Send {
    fn name(&self) -> &'static str;
    /// Declared lookahead in milliseconds (0 for strictly causal).
    fn lookahead_ms(&self) -> u32;
    /// Inference on a single fixed-size frame.
    fn infer_frame(&mut self, frame: &[f32], sample_rate: u32) -> Result<Vec<f32>>;
}

/// Resolve the on-disk directory where accent models would live.
///
/// Mirrors the Whisper models layout (`<app data>/models/`). This function
/// does not create the directory or download anything; it only computes the
/// path so callers can check for user-provided artifacts.
pub fn accent_models_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("models").join("accent")
}

/// Placeholder loader. Always returns an error today; kept so callers can be
/// written against the real signature ahead of a working backend.
pub fn try_load_default_backend(
    _app_data_dir: &Path,
) -> Result<Box<dyn AccentModelBackend>> {
    Err(anyhow!(
        "no accent-conversion backend is compiled in; enable a Cargo feature such as `accent-onnx` when available"
    ))
}
