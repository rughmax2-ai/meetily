'use client';

/**
 * Voice Modulation (Experimental) settings panel.
 *
 * Wires up the Tauri commands exposed by
 * `frontend/src-tauri/src/audio/voice_modulation/commands.rs`.
 *
 * Backend is a scaffold: no accent-conversion model ships today, so selecting
 * the Filipino English profile is silently bypassed until `ready` flips to
 * true. See `frontend/README.md` "Voice Modulation (Experimental)".
 */

import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

type Profile = {
  id: string;
  display_name: string;
  ready: boolean;
  experimental: boolean;
  description: string;
};

type Config = {
  enabled: boolean;
  profile: string;
  strength: number;
  apply_to_recording: boolean;
  apply_to_transcription: boolean;
  max_acceptable_latency_ms: number;
};

type Metrics = {
  processed_chunks: number;
  bypassed_chunks: number;
  error_chunks: number;
  avg_latency_ms: number;
  last_bypass_reason: string | null;
};

export default function VoiceModulationSettings() {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [config, setConfig] = useState<Config | null>(null);
  const [metrics, setMetrics] = useState<Metrics | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refreshMetrics = useCallback(async () => {
    try {
      const m = await invoke<Metrics>('get_voice_modulation_metrics');
      setMetrics(m);
    } catch (e) {
      // Metrics are best-effort; don't surface as a hard error.
      console.warn('get_voice_modulation_metrics failed', e);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [p, c] = await Promise.all([
          invoke<Profile[]>('list_voice_modulation_profiles'),
          invoke<Config>('get_voice_modulation_config'),
        ]);
        if (cancelled) return;
        setProfiles(p);
        setConfig(c);
        await refreshMetrics();
      } catch (e) {
        if (!cancelled) setError(String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [refreshMetrics]);

  useEffect(() => {
    const unlistens: UnlistenFn[] = [];
    (async () => {
      unlistens.push(
        await listen('voice-modulation-status', () => {
          void refreshMetrics();
        }),
      );
      unlistens.push(await listen('voice-modulation-bypassed', () => void refreshMetrics()));
      unlistens.push(await listen('voice-modulation-latency', () => void refreshMetrics()));
    })();
    const interval = setInterval(() => void refreshMetrics(), 2000);
    return () => {
      clearInterval(interval);
      unlistens.forEach((u) => u());
    };
  }, [refreshMetrics]);

  const commit = useCallback(async (next: Config) => {
    setBusy(true);
    setError(null);
    try {
      const saved = await invoke<Config>('set_voice_modulation_config', { config: next });
      setConfig(saved);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  if (!config) {
    return (
      <div className="p-4 text-sm text-gray-500">
        {error ? `Voice modulation unavailable: ${error}` : 'Loading voice modulation settings…'}
      </div>
    );
  }

  const selectedProfile = profiles.find((p) => p.id === config.profile);
  const profileReady = selectedProfile?.ready ?? false;

  return (
    <div className="space-y-4 p-4 border rounded-md">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="font-medium">Voice Modulation (Experimental)</h3>
          <p className="text-xs text-gray-500">
            On-device accent softening for the microphone stream. Off by default. Never applied to
            system/remote audio.
          </p>
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            disabled={busy}
            checked={config.enabled}
            onChange={(e) => commit({ ...config, enabled: e.target.checked })}
          />
          Enable
        </label>
      </div>

      <div>
        <label className="block text-sm font-medium mb-1">Accent Profile</label>
        <select
          className="w-full border rounded-md px-2 py-1 text-sm"
          disabled={busy}
          value={config.profile}
          onChange={(e) => commit({ ...config, profile: e.target.value })}
        >
          {profiles.map((p) => (
            <option key={p.id} value={p.id} disabled={p.experimental && !p.ready}>
              {p.display_name}
              {p.experimental && !p.ready ? ' — not yet available' : ''}
            </option>
          ))}
        </select>
        {selectedProfile && (
          <p className="text-xs text-gray-500 mt-1">{selectedProfile.description}</p>
        )}
      </div>

      <div>
        <label className="block text-sm font-medium mb-1">
          Strength: {config.strength.toFixed(2)}
        </label>
        <input
          type="range"
          min={0}
          max={1}
          step={0.05}
          disabled={busy}
          value={config.strength}
          onChange={(e) => commit({ ...config, strength: Number(e.target.value) })}
          className="w-full"
        />
      </div>

      <div>
        <label className="block text-sm font-medium mb-1">
          Max Latency Budget: {config.max_acceptable_latency_ms} ms
        </label>
        <input
          type="range"
          min={5}
          max={200}
          step={5}
          disabled={busy}
          value={config.max_acceptable_latency_ms}
          onChange={(e) =>
            commit({ ...config, max_acceptable_latency_ms: Number(e.target.value) })
          }
          className="w-full"
        />
        <p className="text-xs text-gray-500">
          If rolling average processing time exceeds this, the mic path auto-bypasses modulation.
        </p>
      </div>

      <div className="space-y-2">
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            disabled={busy}
            checked={config.apply_to_recording}
            onChange={(e) => commit({ ...config, apply_to_recording: e.target.checked })}
          />
          Apply to recording
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            disabled={busy}
            checked={config.apply_to_transcription}
            onChange={(e) => commit({ ...config, apply_to_transcription: e.target.checked })}
          />
          Apply to transcription
          <span className="text-xs text-gray-500">
            (may reduce Whisper accuracy — evaluate carefully)
          </span>
        </label>
      </div>

      <div className="text-xs text-gray-600 border-t pt-2">
        <div>
          Status:{' '}
          {config.enabled
            ? profileReady
              ? 'Active'
              : 'Enabled but bypassed (profile not ready)'
            : 'Disabled'}
        </div>
        {metrics && (
          <div className="grid grid-cols-2 gap-x-4 mt-1">
            <span>Processed: {metrics.processed_chunks}</span>
            <span>Bypassed: {metrics.bypassed_chunks}</span>
            <span>Errors: {metrics.error_chunks}</span>
            <span>Avg latency: {metrics.avg_latency_ms.toFixed(2)} ms</span>
            {metrics.last_bypass_reason && (
              <span className="col-span-2">
                Last bypass reason: {metrics.last_bypass_reason}
              </span>
            )}
          </div>
        )}
        {error && <div className="text-red-600 mt-1">Error: {error}</div>}
      </div>
    </div>
  );
}
