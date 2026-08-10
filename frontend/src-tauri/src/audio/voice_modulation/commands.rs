//! Tauri command surface for voice modulation.
//!
//! Registered in `lib.rs`. The frontend uses these to read/update the
//! per-user config, enumerate available profiles, and poll telemetry.
//!
//! All commands are safe to call whether or not a recording is in progress.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{AccentProfileDescriptor, VoiceModulator};
use super::config::VoiceModulationConfig;
use super::metrics::VoiceModulationMetricsSnapshot;

/// Managed state wrapper. Registered via `.manage(VoiceModulationState(...))`.
pub struct VoiceModulationState(pub Arc<VoiceModulator>);

impl VoiceModulationState {
    pub fn new_disabled() -> Self {
        Self(VoiceModulator::disabled())
    }

    pub fn modulator(&self) -> Arc<VoiceModulator> {
        self.0.clone()
    }
}

#[tauri::command]
pub async fn get_voice_modulation_config(
    state: State<'_, VoiceModulationState>,
) -> Result<VoiceModulationConfig, String> {
    Ok(state.modulator().config().await)
}

#[tauri::command]
pub async fn set_voice_modulation_config<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, VoiceModulationState>,
    config: VoiceModulationConfig,
) -> Result<VoiceModulationConfig, String> {
    // Clamp strength to a sane range up front so persisted values are safe.
    let mut cfg = config;
    cfg.strength = cfg.strength.clamp(0.0, 1.0);

    state.modulator().update_config(cfg.clone()).await;

    // Emit a status event so any listening UI updates immediately.
    let profiles = VoiceModulator::list_profiles();
    let active = profiles.iter().find(|p| p.id == cfg.profile.as_str()).cloned();
    let _ = app.emit(
        "voice-modulation-status",
        serde_json::json!({
            "enabled": cfg.enabled,
            "profile": cfg.profile.as_str(),
            "ready": active.as_ref().map(|p| p.ready).unwrap_or(false),
        }),
    );

    Ok(cfg)
}

#[tauri::command]
pub fn list_voice_modulation_profiles() -> Vec<AccentProfileDescriptor> {
    VoiceModulator::list_profiles()
}

#[tauri::command]
pub async fn get_voice_modulation_metrics(
    state: State<'_, VoiceModulationState>,
) -> Result<VoiceModulationMetricsSnapshot, String> {
    Ok(state.modulator().metrics_snapshot().await)
}

/// Register default state with a Tauri app. Call from `lib.rs` setup.
pub fn init<R: Runtime>(app: &AppHandle<R>) {
    if app.try_state::<VoiceModulationState>().is_none() {
        app.manage(VoiceModulationState::new_disabled());
    }
}
