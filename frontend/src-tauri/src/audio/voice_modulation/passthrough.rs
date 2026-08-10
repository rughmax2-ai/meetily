//! Bit-identical passthrough. Default processor.

use anyhow::Result;

use super::config::AccentProfile;
use super::processor::{AccentProcessor, ProcessingContext};

#[derive(Debug, Default)]
pub struct PassthroughProcessor;

impl PassthroughProcessor {
    pub fn new() -> Self {
        Self
    }
}

impl AccentProcessor for PassthroughProcessor {
    fn name(&self) -> &'static str {
        "passthrough"
    }

    fn profile(&self) -> AccentProfile {
        AccentProfile::Passthrough
    }

    fn expected_latency_ms(&self) -> u32 {
        0
    }

    fn is_ready(&self) -> bool {
        true
    }

    fn process_chunk(
        &mut self,
        input: &[f32],
        _sample_rate: u32,
        _ctx: &ProcessingContext,
    ) -> Result<Vec<f32>> {
        Ok(input.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_bit_identical_output() {
        let mut p = PassthroughProcessor::new();
        let input: Vec<f32> = (0..512).map(|i| (i as f32) * 0.001).collect();
        let out = p
            .process_chunk(&input, 48_000, &ProcessingContext::default())
            .unwrap();
        assert_eq!(out, input);
    }
}
