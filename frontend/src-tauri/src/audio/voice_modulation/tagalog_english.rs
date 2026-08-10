//! Stub for the future Filipino/Tagalog bilingual English accent softener.
//!
//! **Status:** No real accent conversion is implemented. This exists so the
//! rest of the stack (config persistence, UI dropdown, telemetry) can be
//! wired end-to-end. It reports `is_ready() == false` so the manager silently
//! bypasses it, guaranteeing zero effect on recording or transcription until
//! a real backend is dropped in behind the same trait.
//!
//! # Future integration path
//!
//! When a low-latency accent-conversion model becomes viable (see
//! [`super::model_loader`]), replace the body of `process_chunk` with a
//! streaming call into that backend. Keep the trait shape; keep `is_ready`
//! honest.

use anyhow::Result;

use super::config::AccentProfile;
use super::processor::{AccentProcessor, ProcessingContext};

pub struct FilipinoEnglishAccentSoftener {
    /// When a real model is loaded, this becomes `true`.
    model_loaded: bool,
}

impl FilipinoEnglishAccentSoftener {
    pub fn new() -> Self {
        Self { model_loaded: false }
    }
}

impl Default for FilipinoEnglishAccentSoftener {
    fn default() -> Self {
        Self::new()
    }
}

impl AccentProcessor for FilipinoEnglishAccentSoftener {
    fn name(&self) -> &'static str {
        "filipino_english_softener"
    }

    fn profile(&self) -> AccentProfile {
        AccentProfile::FilipinoEnglishSoftener
    }

    fn expected_latency_ms(&self) -> u32 {
        // Advertised budget once a real backend exists. Kept small so the
        // auto-bypass in [`super::VoiceModulator`] triggers immediately if the
        // future model overshoots.
        20
    }

    fn is_ready(&self) -> bool {
        self.model_loaded
    }

    fn process_chunk(
        &mut self,
        input: &[f32],
        _sample_rate: u32,
        _ctx: &ProcessingContext,
    ) -> Result<Vec<f32>> {
        // No model available yet: return raw audio. Auto-bypass logic in the
        // manager also protects the pipeline via `is_ready()`, but returning
        // the input here is a belt-and-braces safety net.
        Ok(input.to_vec())
    }

    fn reset(&mut self) {
        // No streaming state to clear yet.
    }
}
