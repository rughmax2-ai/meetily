//! Experimental DSP scaffold.
//!
//! Intentionally minimal: exposes hooks (gentle high-shelf / formant band gain)
//! that a future real accent-conversion backend can grow around. Right now
//! this is a passthrough so enabling it is safe. Do NOT ship real accent
//! shaping here; put that in a proper backend behind a Cargo feature.

use anyhow::Result;

use super::config::AccentProfile;
use super::processor::{AccentProcessor, ProcessingContext};

#[derive(Debug, Default)]
pub struct PlaceholderDspProcessor {
    // Reserved for future biquad state, formant tracker state, etc.
    // Kept empty to guarantee zero side-effects.
}

impl PlaceholderDspProcessor {
    pub fn new() -> Self {
        Self::default()
    }
}

impl AccentProcessor for PlaceholderDspProcessor {
    fn name(&self) -> &'static str {
        "placeholder_dsp"
    }

    fn profile(&self) -> AccentProfile {
        // Reuse the passthrough profile so this doesn't accidentally appear
        // as a user-selectable option; it's only reachable via tests / future
        // internal wiring.
        AccentProfile::Passthrough
    }

    fn expected_latency_ms(&self) -> u32 {
        1
    }

    fn is_ready(&self) -> bool {
        // Marked not-ready so the manager treats it as bypassed even if
        // accidentally installed. Flip once the DSP scaffold has real
        // behavior AND has been validated.
        false
    }

    fn process_chunk(
        &mut self,
        input: &[f32],
        _sample_rate: u32,
        _ctx: &ProcessingContext,
    ) -> Result<Vec<f32>> {
        // Passthrough today.
        Ok(input.to_vec())
    }
}
