import { useState } from 'react';
import {
  Database,
  Play,
  RefreshCw,
  ShieldCheck,
  Square,
  Wrench,
} from 'lucide-react';
import type { PreflightChecks, SingleplayerState } from '../types';

interface LauncherRunnerViewProps {
  state: SingleplayerState;
  onStateChange: (next: SingleplayerState) => void;
}

export function LauncherRunnerView({ state, onStateChange }: LauncherRunnerViewProps) {
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [adminUsername, setAdminUsername] = useState(state.player.username);
  const [checks, setChecks] = useState<PreflightChecks | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  async function triggerAction(action: string, extra?: Record<string, string>) {
    setBusyAction(action);
    setActionError(null);
    try {
      const res = await fetch('/api/launcher/action', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ action, ...extra }),
      });
      const data = await res.json();
      if (data.state) {
        onStateChange(data.state);
      }
      if (data.checks) {
        setChecks(data.checks);
      }
      if (!res.ok) {
        setActionError(data.error || 'Launcher command failed');
      }
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Network error');
    } finally {
      setBusyAction(null);
    }
  }

  return (
    <div className="space-y-8">
      <section className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between border-b border-slate-800 pb-6">
        <div className="space-y-2 max-w-3xl">
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-slate-50 text-balance">
            Singleplayer Launcher &amp; Process Runner
          </h1>
          <p className="text-sm text-slate-400 leading-relaxed">
            Interactive mirror of <span className="font-mono text-slate-200">rs2009-launcher</span>.
            Replaces <span className="font-mono text-slate-200">launch.sh</span>,{' '}
            <span className="font-mono text-slate-200">launch.bat</span>, and{' '}
            <span className="font-mono text-slate-200">run-linux.sh</span> with deterministic port
            probes, path validation, store initialization, and admin rights management.
          </p>
        </div>

        <div className="flex items-center gap-3 shrink-0">
          {state.serverRunning ? (
            <button
              onClick={() => triggerAction('stop-server')}
              disabled={busyAction !== null}
              className="px-4 py-2 text-xs font-medium bg-red-600 hover:bg-red-500 text-white rounded-md transition-colors flex items-center gap-2 whitespace-nowrap shrink-0 cursor-pointer disabled:opacity-50"
            >
              <Square className="w-3.5 h-3.5" />
              <span>Stop World Server</span>
            </button>
          ) : (
            <button
              onClick={() => triggerAction('start-server')}
              disabled={busyAction !== null}
              className="px-4 py-2 text-xs font-medium bg-orange-600 hover:bg-orange-500 text-white rounded-md transition-colors flex items-center gap-2 whitespace-nowrap shrink-0 cursor-pointer disabled:opacity-50"
            >
              <Play className="w-3.5 h-3.5" />
              <span>Start World Server</span>
            </button>
          )}
        </div>
      </section>

      {actionError && (
        <div className="p-4 border border-red-900/70 bg-red-950/30 rounded-lg text-xs text-red-300">
          <span className="font-semibold text-red-200">Launcher Error:</span> {actionError}
        </div>
      )}

      <section className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4 border-b border-slate-800 pb-6">
        <div className="p-4 border border-slate-800 bg-slate-900/40 rounded-lg space-y-1">
          <div className="text-xs text-slate-400">Server Runtime</div>
          <div className={`text-base font-semibold ${state.serverRunning ? 'text-emerald-400' : 'text-slate-200'}`}>
            {state.serverRunning ? 'Running (600ms tick)' : 'Stopped'}
          </div>
          <div className="text-xs text-slate-500 font-mono tabular-nums">
            Tick #{state.tickCount.toLocaleString()}
          </div>
        </div>

        <div className="p-4 border border-slate-800 bg-slate-900/40 rounded-lg space-y-1">
          <div className="text-xs text-slate-400">TCP Listeners</div>
          <div className="text-base font-semibold text-slate-100 font-mono tabular-nums">
            :{state.clientConfig.server_port} / :{state.clientConfig.js5_port}
          </div>
          <div className="text-xs text-slate-500">Game · JS5 &amp; World List</div>
        </div>

        <div className="p-4 border border-slate-800 bg-slate-900/40 rounded-lg space-y-1">
          <div className="text-xs text-slate-400">Local Economy Store</div>
          <div className={`text-base font-semibold ${state.dbInitialized ? 'text-emerald-400' : 'text-amber-400'}`}>
            {state.dbInitialized ? 'Initialized' : 'Pending Init'}
          </div>
          <div className="text-xs text-slate-500 font-mono">data/eco/grandexchange.db</div>
        </div>

        <div className="p-4 border border-slate-800 bg-slate-900/40 rounded-lg space-y-1">
          <div className="text-xs text-slate-400">Active Profile</div>
          <div className="text-base font-semibold text-slate-100 font-mono truncate">
            {state.player.username}
          </div>
          <div className="text-xs text-slate-500 font-mono tabular-nums">
            Rights: {state.player.rights} ({state.player.rights === 2 ? 'Admin' : 'Standard'})
          </div>
        </div>
      </section>

      <section className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        <div className="lg:col-span-5 space-y-4">
          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <h2 className="text-sm font-semibold text-slate-100">Launcher Subcommands</h2>

            <div className="space-y-2.5">
              <button
                onClick={() => triggerAction('preflight')}
                disabled={busyAction !== null}
                className="w-full px-4 py-2.5 text-left text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded-md transition-colors flex items-center justify-between cursor-pointer disabled:opacity-50"
              >
                <span className="flex items-center gap-2">
                  <Wrench className="w-3.5 h-3.5 text-orange-400" />
                  <span>Run Preflight &amp; Socket Probe</span>
                </span>
                <span className="font-mono text-slate-400">validate</span>
              </button>

              <button
                onClick={() => triggerAction('init-db')}
                disabled={busyAction !== null}
                className="w-full px-4 py-2.5 text-left text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded-md transition-colors flex items-center justify-between cursor-pointer disabled:opacity-50"
              >
                <span className="flex items-center gap-2">
                  <Database className="w-3.5 h-3.5 text-emerald-400" />
                  <span>Initialize Store &amp; Sync Cache</span>
                </span>
                <span className="font-mono text-slate-400">init-db</span>
              </button>

              <button
                onClick={() => triggerAction('reset-db')}
                disabled={busyAction !== null}
                className="w-full px-4 py-2.5 text-left text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded-md transition-colors flex items-center justify-between cursor-pointer disabled:opacity-50"
              >
                <span className="flex items-center gap-2">
                  <RefreshCw className="w-3.5 h-3.5 text-amber-400" />
                  <span>Reset Singleplayer Database</span>
                </span>
                <span className="font-mono text-slate-400">reset-db</span>
              </button>
            </div>

            <div className="pt-3 border-t border-slate-800 space-y-2.5">
              <label className="block text-xs font-medium text-slate-300">
                Grant Administrator Rights (rights = 2)
              </label>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={adminUsername}
                  onChange={(e) => setAdminUsername(e.target.value)}
                  placeholder="Player username"
                  className="flex-1 min-w-0 px-3 py-2 text-xs font-mono bg-slate-950 border border-slate-800 rounded text-slate-100 focus:outline-none focus:border-orange-500"
                />
                <button
                  onClick={() => triggerAction('grant-admin', { username: adminUsername })}
                  disabled={busyAction !== null || !adminUsername.trim()}
                  className="px-3.5 py-2 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer disabled:opacity-50"
                >
                  <ShieldCheck className="w-3.5 h-3.5 text-orange-400" />
                  <span>Grant Admin</span>
                </button>
              </div>
            </div>
          </div>

          {checks && (
            <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-3">
              <h3 className="text-sm font-semibold text-slate-100">Preflight Diagnostic Results</h3>
              <dl className="divide-y divide-slate-800/70 text-xs">
                <div className="py-2 flex items-center justify-between">
                  <dt className="text-slate-400">Install Path Space Check</dt>
                  <dd className={checks.hasSpaces ? 'text-red-400 font-medium' : 'text-emerald-400 font-medium'}>
                    {checks.hasSpaces ? 'Failed (Contains spaces)' : 'Passed (No spaces)'}
                  </dd>
                </div>
                <div className="py-2 flex items-center justify-between">
                  <dt className="text-slate-400">Game Port ({state.clientConfig.server_port})</dt>
                  <dd className={checks.gamePortFree ? 'text-emerald-400 font-medium' : 'text-amber-400 font-medium'}>
                    {checks.gamePortFree ? 'Available' : 'Bound'}
                  </dd>
                </div>
                <div className="py-2 flex items-center justify-between">
                  <dt className="text-slate-400">JS5 / World List Port ({state.clientConfig.js5_port})</dt>
                  <dd className={checks.js5PortFree ? 'text-emerald-400 font-medium' : 'text-amber-400 font-medium'}>
                    {checks.js5PortFree ? 'Available' : 'Bound'}
                  </dd>
                </div>
                <div className="py-2 flex items-center justify-between">
                  <dt className="text-slate-400">XP Rate Guardrail</dt>
                  <dd className={checks.xpRateValid ? 'text-emerald-400 font-medium' : 'text-red-400 font-medium'}>
                    {checks.xpRateValid ? 'Within Bounds' : 'Exceeded'}
                  </dd>
                </div>
              </dl>
            </div>
          )}
        </div>

        <div className="lg:col-span-7 border border-slate-800 bg-slate-900/40 rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between">
            <h2 className="text-sm font-semibold text-slate-100">Launcher &amp; Server Event Log</h2>
            <span className="text-xs font-mono text-slate-500 tabular-nums">
              {state.launcherLogs.length} entries
            </span>
          </div>
          <div className="bg-[#080c12] max-h-[440px] overflow-y-auto divide-y divide-slate-800/50 font-mono text-xs">
            {[...state.launcherLogs].reverse().map((entry) => (
              <div key={entry.id} className="px-4 py-2.5 flex items-start gap-3">
                <span className="text-slate-500 tabular-nums shrink-0">
                  {new Date(entry.timestamp).toLocaleTimeString([], { hour12: false })}
                </span>
                <span
                  className={`shrink-0 font-medium ${
                    entry.level === 'ERROR'
                      ? 'text-red-400'
                      : entry.level === 'WARN'
                        ? 'text-amber-400'
                        : 'text-emerald-400'
                  }`}
                >
                  {entry.level}
                </span>
                <span className="text-orange-400 shrink-0">{entry.component}</span>
                <span className="text-slate-300 break-words">{entry.message}</span>
              </div>
            ))}
          </div>
        </div>
      </section>
    </div>
  );
}
