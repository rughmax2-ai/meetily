//! Rolling latency + bypass telemetry for voice modulation.
//!
//! Cheap, lock-free-ish accumulator over a fixed window. Not a real histogram
//! yet; we track sum/max/count so the UI can display an average and a
//! headroom indicator. Extend to p50/p95 when there's actual data to shape.

use std::collections::VecDeque;
use std::time::Duration;

use serde::Serialize;

const WINDOW: usize = 128;

#[derive(Debug, Default)]
pub struct VoiceModulationMetrics {
    samples_us: VecDeque<u64>,
    processed_chunks: u64,
    bypassed_chunks: u64,
    errors: u64,
    last_bypass_reason: Option<String>,
}

impl VoiceModulationMetrics {
    pub fn new() -> Self {
        Self {
            samples_us: VecDeque::with_capacity(WINDOW),
            ..Default::default()
        }
    }

    pub fn record_processed(&mut self, elapsed: Duration) {
        let us = elapsed.as_micros() as u64;
        if self.samples_us.len() == WINDOW {
            self.samples_us.pop_front();
        }
        self.samples_us.push_back(us);
        self.processed_chunks = self.processed_chunks.saturating_add(1);
    }

    pub fn record_bypass(&mut self, reason: impl Into<String>) {
        self.bypassed_chunks = self.bypassed_chunks.saturating_add(1);
        self.last_bypass_reason = Some(reason.into());
    }

    pub fn record_error(&mut self) {
        self.errors = self.errors.saturating_add(1);
    }

    pub fn avg_latency_ms(&self) -> f32 {
        if self.samples_us.is_empty() {
            return 0.0;
        }
        let sum: u64 = self.samples_us.iter().sum();
        (sum as f32) / (self.samples_us.len() as f32) / 1000.0
    }

    pub fn max_latency_ms(&self) -> f32 {
        self.samples_us
            .iter()
            .copied()
            .max()
            .map(|v| (v as f32) / 1000.0)
            .unwrap_or(0.0)
    }

    pub fn snapshot(&self) -> VoiceModulationMetricsSnapshot {
        VoiceModulationMetricsSnapshot {
            avg_latency_ms: self.avg_latency_ms(),
            max_latency_ms: self.max_latency_ms(),
            processed_chunks: self.processed_chunks,
            bypassed_chunks: self.bypassed_chunks,
            errors: self.errors,
            last_bypass_reason: self.last_bypass_reason.clone(),
        }
    }
}

/// Serializable snapshot handed to the frontend via a Tauri command.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceModulationMetricsSnapshot {
    pub avg_latency_ms: f32,
    pub max_latency_ms: f32,
    pub processed_chunks: u64,
    pub bypassed_chunks: u64,
    pub errors: u64,
    pub last_bypass_reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_recent_window() {
        let mut m = VoiceModulationMetrics::new();
        m.record_processed(Duration::from_micros(1000));
        m.record_processed(Duration::from_micros(3000));
        assert!((m.avg_latency_ms() - 2.0).abs() < 1e-3);
        assert_eq!(m.processed_chunks, 2);
    }

    #[test]
    fn bypass_is_tracked() {
        let mut m = VoiceModulationMetrics::new();
        m.record_bypass("test");
        let s = m.snapshot();
        assert_eq!(s.bypassed_chunks, 1);
        assert_eq!(s.last_bypass_reason.as_deref(), Some("test"));
    }
}
