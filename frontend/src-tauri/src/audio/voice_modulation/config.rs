//! Configuration for the voice modulation subsystem.
//!
//! Off by default. Never enable implicitly. All fields are additive so older
//! persisted settings deserialize with defaults.

use serde::{Deserialize, Serialize};

/// Which accent-shaping profile to run.
///
/// Only `Passthrough` is functional today. Other variants exist so the UI and
/// persistence layer can round-trip user selections while the real backends
/// are still being scaffolded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentProfile {
    /// Bit-identical output. Default.
    Passthrough,
    /// Placeholder for the future Filipino/Tagalog bilingual English softener.
    /// Currently falls through to passthrough; UI should mark it "preview".
    FilipinoEnglishSoftener,
}

impl Default for AccentProfile {
    fn default() -> Self {
        AccentProfile::Passthrough
    }
}

impl AccentProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccentProfile::Passthrough => "passthrough",
            AccentProfile::FilipinoEnglishSoftener => "filipino_english_softener",
        }
    }
}

/// User-facing configuration for voice modulation.
///
/// Persisted alongside other recording preferences. All fields have defaults
/// so a missing block on disk deserializes to a fully-disabled config.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceModulationConfig {
    /// Master enable flag. Off by default.
    #[serde(default)]
    pub enabled: bool,

    /// Which profile to run when enabled.
    #[serde(default)]
    pub profile: AccentProfile,

    /// Reserved for future model conditioning strength (0.0..=1.0).
    #[serde(default = "default_strength")]
    pub strength: f32,

    /// Route modulated audio into the recording file.
    #[serde(default)]
    pub apply_to_recording: bool,

    /// Route modulated audio into the transcription (VAD/Whisper) path.
    #[serde(default)]
    pub apply_to_transcription: bool,

    /// Auto-bypass threshold. If the processor's rolling average exceeds this
    /// many milliseconds per chunk, the pipeline silently reverts to raw mic
    /// audio and emits a `voice-modulation-bypassed` event.
    #[serde(default = "default_max_latency_ms")]
    pub max_acceptable_latency_ms: u32,
}

fn default_strength() -> f32 {
    0.5
}

fn default_max_latency_ms() -> u32 {
    40
}

impl Default for VoiceModulationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            profile: AccentProfile::default(),
            strength: default_strength(),
            apply_to_recording: false,
            apply_to_transcription: false,
            max_acceptable_latency_ms: default_max_latency_ms(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_disabled_and_passthrough() {
        let c = VoiceModulationConfig::default();
        assert!(!c.enabled);
        assert_eq!(c.profile, AccentProfile::Passthrough);
        assert!(!c.apply_to_recording);
        assert!(!c.apply_to_transcription);
    }

    #[test]
    fn missing_fields_deserialize_to_defaults() {
        let json = "{}";
        let c: VoiceModulationConfig = serde_json::from_str(json).unwrap();
        assert!(!c.enabled);
        assert_eq!(c.profile, AccentProfile::Passthrough);
        assert_eq!(c.max_acceptable_latency_ms, default_max_latency_ms());
    }

    #[test]
    fn round_trip_serde() {
        let c = VoiceModulationConfig {
            enabled: true,
            profile: AccentProfile::FilipinoEnglishSoftener,
            strength: 0.75,
            apply_to_recording: true,
            apply_to_transcription: false,
            max_acceptable_latency_ms: 30,
        };
        let s = serde_json::to_string(&c).unwrap();
        let back: VoiceModulationConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(back.enabled, c.enabled);
        assert_eq!(back.profile, c.profile);
        assert!((back.strength - c.strength).abs() < f32::EPSILON);
        assert_eq!(back.max_acceptable_latency_ms, c.max_acceptable_latency_ms);
    }
}
