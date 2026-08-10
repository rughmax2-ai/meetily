//! Voice modulation subsystem.
//!
//! Sits between microphone capture and the downstream mixer/VAD paths in
//! [`crate::audio::pipeline`]. When disabled or bypassed, incoming audio is
//! forwarded unchanged, so this module is safe to leave wired in permanently.
//!
//! # Design notes
//!
//! * Trait-based ([`processor::AccentProcessor`]) so future ONNX / GGML /
//!   native DSP backends slot in behind a stable API.
//! * Hot-swappable: profile changes at runtime don't require restarting a
//!   recording.
//! * Fail-safe: any processor error or over-budget latency causes the
//!   [`VoiceModulator`] to fall through with raw audio and emit a bypass
//!   event so the UI can inform the user.
//! * Privacy-first: everything runs locally. See [`model_loader`] for the
//!   local-only model policy.

pub mod commands;
pub mod config;
pub mod metrics;
pub mod model_loader;
pub mod passthrough;
pub mod placeholder_dsp;
pub mod processor;
pub mod tagalog_english;

use std::sync::Arc;
use std::time::Instant;

use log::{debug, warn};
use tokio::sync::RwLock;

use self::config::{AccentProfile, VoiceModulationConfig};
use self::metrics::{VoiceModulationMetrics, VoiceModulationMetricsSnapshot};
use self::passthrough::PassthroughProcessor;
use self::processor::{AccentProcessor, ProcessingContext};
use self::tagalog_english::FilipinoEnglishAccentSoftener;

/// Result of a single modulation call. Callers use this both for the audio
/// itself and to decide whether to fan modulated audio to recording vs
/// transcription paths.
pub struct ModulationOutcome {
    /// Audio to feed downstream. Always safe to use.
    pub samples: Vec<f32>,
    /// `true` if the processor actually ran and its output is being returned.
    /// `false` if we fell through with raw audio (disabled, not ready,
    /// over-budget, or errored).
    pub modulated: bool,
}

/// User-visible profile descriptor exposed via a Tauri command so the UI can
/// enable/disable options.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AccentProfileDescriptor {
    pub id: &'static str,
    pub display_name: &'static str,
    pub ready: bool,
    pub experimental: bool,
    pub description: &'static str,
}

/// Orchestrator around a boxed [`AccentProcessor`]. Cheap to clone (`Arc`) so
/// the pipeline task and Tauri commands can share the same instance.
pub struct VoiceModulator {
    processor: RwLock<Box<dyn AccentProcessor>>,
    config: RwLock<VoiceModulationConfig>,
    metrics: RwLock<VoiceModulationMetrics>,
}

impl VoiceModulator {
    pub fn new(config: VoiceModulationConfig) -> Arc<Self> {
        let processor = build_processor(config.profile);
        Arc::new(Self {
            processor: RwLock::new(processor),
            config: RwLock::new(config),
            metrics: RwLock::new(VoiceModulationMetrics::new()),
        })
    }

    /// Convenience constructor with all defaults (disabled, passthrough).
    pub fn disabled() -> Arc<Self> {
        Self::new(VoiceModulationConfig::default())
    }

    /// Current config snapshot.
    pub async fn config(&self) -> VoiceModulationConfig {
        self.config.read().await.clone()
    }

    /// Replace config. If the profile changed, rebuild the processor.
    pub async fn update_config(&self, new_config: VoiceModulationConfig) {
        let mut current = self.config.write().await;
        let profile_changed = current.profile != new_config.profile;
        *current = new_config;
        drop(current);
        if profile_changed {
            let cfg = self.config.read().await.clone();
            let mut proc = self.processor.write().await;
            *proc = build_processor(cfg.profile);
        }
    }

    /// Read the current metrics snapshot.
    pub async fn metrics_snapshot(&self) -> VoiceModulationMetricsSnapshot {
        self.metrics.read().await.snapshot()
    }

    /// Reset streaming state (call on recording start/stop).
    pub async fn reset(&self) {
        self.processor.write().await.reset();
    }

    /// Process one microphone chunk. Never returns an error; on any failure
    /// path the raw audio is returned with `modulated == false`.
    ///
    /// This is the single hot-path entry point used by
    /// [`crate::audio::pipeline`] on the mic branch.
    pub async fn process_mic_chunk(&self, chunk_id: u64, samples: &[f32], sample_rate: u32) -> ModulationOutcome {
        let cfg = { self.config.read().await.clone() };
        if !cfg.enabled {
            return ModulationOutcome { samples: samples.to_vec(), modulated: false };
        }

        // Quick ready check without holding the processor lock across the
        // (potentially heavier) inference call below.
        let ready = { self.processor.read().await.is_ready() };
        if !ready {
            self.metrics.write().await.record_bypass("processor_not_ready");
            return ModulationOutcome { samples: samples.to_vec(), modulated: false };
        }

        let ctx = ProcessingContext { chunk_id, strength: cfg.strength };
        let start = Instant::now();
        let processed = {
            let mut proc = self.processor.write().await;
            proc.process_chunk(samples, sample_rate, &ctx)
        };
        let elapsed = start.elapsed();

        match processed {
            Ok(out) => {
                let mut m = self.metrics.write().await;
                m.record_processed(elapsed);
                // Auto-bypass on rolling average latency budget.
                let budget = cfg.max_acceptable_latency_ms as f32;
                if budget > 0.0 && m.avg_latency_ms() > budget {
                    m.record_bypass("latency_over_budget");
                    warn!(
                        "voice_modulation: rolling latency {:.2}ms > budget {}ms — bypassing chunk {}",
                        m.avg_latency_ms(),
                        cfg.max_acceptable_latency_ms,
                        chunk_id
                    );
                    return ModulationOutcome { samples: samples.to_vec(), modulated: false };
                }
                debug!(
                    "voice_modulation: chunk {} processed in {:.2}ms",
                    chunk_id,
                    elapsed.as_secs_f32() * 1000.0
                );
                ModulationOutcome { samples: out, modulated: true }
            }
            Err(e) => {
                let mut m = self.metrics.write().await;
                m.record_error();
                m.record_bypass("processor_error");
                warn!("voice_modulation: processor error on chunk {}: {}", chunk_id, e);
                ModulationOutcome { samples: samples.to_vec(), modulated: false }
            }
        }
    }

    /// Enumerate profiles for the UI. Order matters (first is default).
    pub fn list_profiles() -> Vec<AccentProfileDescriptor> {
        vec![
            AccentProfileDescriptor {
                id: AccentProfile::Passthrough.as_str(),
                display_name: "Passthrough",
                ready: true,
                experimental: false,
                description: "No modulation. Recording and transcription see raw microphone audio.",
            },
            AccentProfileDescriptor {
                id: AccentProfile::FilipinoEnglishSoftener.as_str(),
                display_name: "Filipino English Softener (Preview)",
                ready: FilipinoEnglishAccentSoftener::new().is_ready(),
                experimental: true,
                description: "Reserved for a future local accent-conversion model targeting Filipino/Tagalog bilingual English speakers. Not yet available; selecting this profile is silently bypassed.",
            },
        ]
    }
}

fn build_processor(profile: AccentProfile) -> Box<dyn AccentProcessor> {
    match profile {
        AccentProfile::Passthrough => Box::new(PassthroughProcessor::new()),
        AccentProfile::FilipinoEnglishSoftener => Box::new(FilipinoEnglishAccentSoftener::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn disabled_config_returns_raw_and_not_modulated() {
        let vm = VoiceModulator::disabled();
        let input = vec![0.1, -0.2, 0.3, -0.4];
        let out = vm.process_mic_chunk(1, &input, 48_000).await;
        assert_eq!(out.samples, input);
        assert!(!out.modulated);
    }

    #[tokio::test]
    async fn enabled_passthrough_is_bit_identical() {
        let cfg = VoiceModulationConfig {
            enabled: true,
            profile: AccentProfile::Passthrough,
            ..Default::default()
        };
        let vm = VoiceModulator::new(cfg);
        let input: Vec<f32> = (0..256).map(|i| (i as f32) * 0.001).collect();
        let out = vm.process_mic_chunk(2, &input, 48_000).await;
        assert_eq!(out.samples, input);
        assert!(out.modulated);
    }

    #[tokio::test]
    async fn filipino_profile_bypasses_when_not_ready() {
        let cfg = VoiceModulationConfig {
            enabled: true,
            profile: AccentProfile::FilipinoEnglishSoftener,
            ..Default::default()
        };
        let vm = VoiceModulator::new(cfg);
        let input = vec![0.5f32; 128];
        let out = vm.process_mic_chunk(3, &input, 48_000).await;
        assert_eq!(out.samples, input, "must fall through raw");
        assert!(!out.modulated, "profile is not ready yet");
        let snap = vm.metrics_snapshot().await;
        assert!(snap.bypassed_chunks >= 1);
    }

    #[tokio::test]
    async fn profile_swap_rebuilds_processor() {
        let vm = VoiceModulator::disabled();
        let new_cfg = VoiceModulationConfig {
            enabled: true,
            profile: AccentProfile::FilipinoEnglishSoftener,
            ..Default::default()
        };
        vm.update_config(new_cfg).await;
        let cfg = vm.config().await;
        assert_eq!(cfg.profile, AccentProfile::FilipinoEnglishSoftener);
    }
}
