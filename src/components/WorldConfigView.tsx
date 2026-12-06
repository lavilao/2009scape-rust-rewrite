import { useState } from 'react';
import { RotateCcw, Save } from 'lucide-react';
import type { ClientConfig, SingleplayerState, WorldProps } from '../types';

interface WorldConfigViewProps {
  state: SingleplayerState;
  onStateChange: (next: SingleplayerState) => void;
}

export function WorldConfigView({ state, onStateChange }: WorldConfigViewProps) {
  const [clientCfg, setClientCfg] = useState<ClientConfig>(state.clientConfig);
  const [worldProps, setWorldProps] = useState<WorldProps>(state.worldProps);
  const [installPath, setInstallPath] = useState<string>(state.installPath);
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{ type: 'ok' | 'err'; text: string } | null>(null);

  const maxXpAllowed = state.player.isHardcoreIronman ? 10.0 : 5.0;

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setStatusMsg(null);
    try {
      const res = await fetch('/api/config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ clientConfig: clientCfg, worldProps, installPath }),
      });
      const data = await res.json();
      if (!res.ok) {
        setStatusMsg({ type: 'err', text: data.error || 'Configuration validation failed' });
        return;
      }
      onStateChange(data);
      setStatusMsg({ type: 'ok', text: 'Saved config.json and worldprops/default.conf.' });
    } catch (err) {
      setStatusMsg({
        type: 'err',
        text: err instanceof Error ? err.message : 'Failed to persist configuration',
      });
    } finally {
      setSaving(false);
    }
  }

  function handleRevert() {
    setClientCfg(state.clientConfig);
    setWorldProps(state.worldProps);
    setInstallPath(state.installPath);
    setStatusMsg(null);
  }

  const confPreview = `[server]
log_level = "${worldProps.log_level}"
secret_key = "${worldProps.secret_key}"
preload_map = ${worldProps.preload_map}
use_auth = ${worldProps.use_auth}
noauth_default_admin = ${worldProps.noauth_default_admin}

[world]
name = "${worldProps.world_name}"
world_id = "${worldProps.world_id}"
members = ${worldProps.members}
activity = "${worldProps.activity}"
new_player_location = "${worldProps.new_player_location}"
home_location = "${worldProps.home_location}"
enable_bots = ${worldProps.enable_bots}
max_adv_bots = ${worldProps.max_adv_bots}
default_xp_rate = ${worldProps.default_xp_rate.toFixed(1)}
ironman = ${worldProps.ironman_enabled}
runecrafting_formula_revision = ${worldProps.runecrafting_formula_revision}`;

  return (
    <div className="space-y-8">
      <section className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between border-b border-slate-800 pb-6">
        <div className="space-y-2 max-w-3xl">
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-slate-50 text-balance">
            World Properties &amp; Client Config
          </h1>
          <p className="text-sm text-slate-400 leading-relaxed">
            Validates settings using the exact rules in <span className="font-mono text-slate-200">rs2009-config</span>:
            non-colliding TCP ports, RS2 coordinate triples, and 2009Scape XP rate limits (max{' '}
            <span className="font-mono text-slate-200 tabular-nums">5.0x</span> Standard or{' '}
            <span className="font-mono text-slate-200 tabular-nums">10.0x</span> Hardcore Ironman).
          </p>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={handleRevert}
            className="px-3.5 py-2 text-xs font-medium text-slate-300 bg-slate-800 hover:bg-slate-700 rounded-md transition-colors flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>Revert</span>
          </button>
          <button
            type="submit"
            form="world-config-form"
            disabled={saving}
            className="px-4 py-2 text-xs font-medium text-white bg-orange-600 hover:bg-orange-500 rounded-md transition-colors flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer disabled:opacity-50"
          >
            <Save className="w-3.5 h-3.5" />
            <span>{saving ? 'Validating...' : 'Validate & Save'}</span>
          </button>
        </div>
      </section>

      {statusMsg && (
        <div
          className={`p-4 rounded-lg border text-xs ${
            statusMsg.type === 'ok'
              ? 'border-emerald-900/70 bg-emerald-950/30 text-emerald-300'
              : 'border-red-900/70 bg-red-950/30 text-red-300'
          }`}
        >
          {statusMsg.text}
        </div>
      )}

      <form id="world-config-form" onSubmit={handleSave} className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        <div className="lg:col-span-7 space-y-6">
          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <h2 className="text-sm font-semibold text-slate-100">Client Network &amp; Path Settings</h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
              <label className="space-y-1.5 sm:col-span-2">
                <span className="text-slate-300 block">Installation Directory (must be space-free)</span>
                <input
                  type="text"
                  value={installPath}
                  onChange={(e) => setInstallPath(e.target.value)}
                  className="w-full px-3 py-2 font-mono bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">Game Server Port (server_port)</span>
                <input
                  type="number"
                  value={clientCfg.server_port}
                  onChange={(e) => setClientCfg({ ...clientCfg, server_port: Number(e.target.value) })}
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">World List / JS5 Port (wl_port)</span>
                <input
                  type="number"
                  value={clientCfg.wl_port}
                  onChange={(e) =>
                    setClientCfg({
                      ...clientCfg,
                      wl_port: Number(e.target.value),
                      js5_port: Number(e.target.value),
                    })
                  }
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">Bind Host (ip_address)</span>
                <input
                  type="text"
                  value={clientCfg.ip_address}
                  onChange={(e) => setClientCfg({ ...clientCfg, ip_address: e.target.value })}
                  className="w-full px-3 py-2 font-mono bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">Target Client FPS</span>
                <input
                  type="number"
                  value={clientCfg.fps}
                  onChange={(e) => setClientCfg({ ...clientCfg, fps: Number(e.target.value) })}
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>
            </div>
          </div>

          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <h2 className="text-sm font-semibold text-slate-100">World Rules &amp; Rates</h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
              <label className="space-y-1.5">
                <span className="text-slate-300 block">World Name</span>
                <input
                  type="text"
                  value={worldProps.world_name}
                  onChange={(e) => setWorldProps({ ...worldProps, world_name: e.target.value })}
                  className="w-full px-3 py-2 font-mono bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">
                  Default XP Rate (Max {maxXpAllowed.toFixed(1)}x)
                </span>
                <input
                  type="number"
                  step="0.5"
                  value={worldProps.default_xp_rate}
                  onChange={(e) =>
                    setWorldProps({ ...worldProps, default_xp_rate: Number(e.target.value) })
                  }
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">New Player Spawn (x,y,plane)</span>
                <input
                  type="text"
                  value={worldProps.new_player_location}
                  onChange={(e) =>
                    setWorldProps({ ...worldProps, new_player_location: e.target.value })
                  }
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="space-y-1.5">
                <span className="text-slate-300 block">Home Teleport (x,y,plane)</span>
                <input
                  type="text"
                  value={worldProps.home_location}
                  onChange={(e) => setWorldProps({ ...worldProps, home_location: e.target.value })}
                  className="w-full px-3 py-2 font-mono tabular-nums bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
              </label>

              <label className="flex items-center gap-2.5 pt-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={worldProps.enable_bots}
                  onChange={(e) => setWorldProps({ ...worldProps, enable_bots: e.target.checked })}
                  className="rounded border-slate-700 bg-slate-950 accent-orange-600"
                />
                <span className="text-slate-300">Enable Ambient Bots ({worldProps.max_adv_bots} max)</span>
              </label>

              <label className="flex items-center gap-2.5 pt-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={worldProps.members}
                  onChange={(e) => setWorldProps({ ...worldProps, members: e.target.checked })}
                  className="rounded border-slate-700 bg-slate-950 accent-orange-600"
                />
                <span className="text-slate-300">Members World Enabled</span>
              </label>
            </div>
          </div>
        </div>

        <div className="lg:col-span-5 space-y-6">
          <div className="border border-slate-800 bg-slate-900/40 rounded-lg overflow-hidden">
            <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between">
              <span className="text-xs font-mono text-slate-200">game/config.json</span>
              <span className="text-[11px] font-mono text-slate-500">ClientConfig</span>
            </div>
            <pre className="p-4 bg-[#080c12] text-xs font-mono text-slate-300 overflow-x-auto leading-relaxed">
              {JSON.stringify(clientCfg, null, 2)}
            </pre>
          </div>

          <div className="border border-slate-800 bg-slate-900/40 rounded-lg overflow-hidden">
            <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between">
              <span className="text-xs font-mono text-slate-200">game/worldprops/default.conf</span>
              <span className="text-[11px] font-mono text-slate-500">WorldProps</span>
            </div>
            <pre className="p-4 bg-[#080c12] text-xs font-mono text-slate-300 overflow-x-auto leading-relaxed">
              {confPreview}
            </pre>
          </div>
        </div>
      </form>
    </div>
  );
}
