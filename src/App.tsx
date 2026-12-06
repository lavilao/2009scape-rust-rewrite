import { useEffect, useState } from 'react';
import { Download } from 'lucide-react';
import { EmulatorView } from './components/EmulatorView';
import { LauncherRunnerView } from './components/LauncherRunnerView';
import { RustWorkspaceView } from './components/RustWorkspaceView';
import { WorldConfigView } from './components/WorldConfigView';
import type { ActiveTab, SingleplayerState } from './types';

const NAV_ITEMS: Array<{ id: ActiveTab; label: string }> = [
  { id: 'workspace', label: 'Rust Workspace' },
  { id: 'runner', label: 'Launcher Runner' },
  { id: 'config', label: 'World Config' },
  { id: 'emulator', label: 'RS2 530 Emulator' },
];

export default function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>('workspace');
  const [state, setState] = useState<SingleplayerState | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetch('/api/state')
      .then((res) => {
        if (!res.ok) throw new Error('Failed to load singleplayer runtime state');
        return res.json();
      })
      .then((data: SingleplayerState) => {
        if (!cancelled) setState(data);
      })
      .catch((err: Error) => {
        if (!cancelled) setLoadError(err.message);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <div className="min-h-screen flex flex-col bg-[#0b0f17] text-slate-200">
      <header className="border-b border-slate-800/90 bg-[#0b0f17]/95 sticky top-0 z-20 backdrop-blur">
        <div className="max-w-7xl mx-auto px-6 h-16 flex items-center justify-between gap-8">
          <a
            href="#workspace"
            onClick={(e) => {
              e.preventDefault();
              setActiveTab('workspace');
            }}
            className="text-base font-semibold tracking-tight text-slate-50 whitespace-nowrap shrink-0"
          >
            2009Scape Rust
          </a>

          <nav className="flex items-center gap-6 overflow-x-auto">
            {NAV_ITEMS.map((item) => {
              const isActive = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveTab(item.id)}
                  className={`py-5 text-sm font-medium border-b-2 transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                    isActive
                      ? 'border-orange-500 text-slate-50'
                      : 'border-transparent text-slate-400 hover:text-slate-100'
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
          </nav>

          <div className="shrink-0">
            <a
              href="/api/rust/bundle.tar.gz"
              download="2009scape-singleplayer-rust.tar.gz"
              className="px-4 py-2 text-xs font-medium text-white bg-orange-600 hover:bg-orange-500 rounded-md transition-colors inline-flex items-center gap-2 whitespace-nowrap shrink-0"
            >
              <Download className="w-3.5 h-3.5" />
              <span>Download Rust Crate</span>
            </a>
          </div>
        </div>
      </header>

      <main className="flex-1 max-w-7xl w-full mx-auto px-6 py-8">
        {loading ? (
          <div className="py-16 text-sm text-slate-400">Loading singleplayer workspace...</div>
        ) : loadError || !state ? (
          <div className="p-6 border border-red-900/60 bg-red-950/30 rounded-lg text-sm text-red-300">
            {loadError || 'Unable to connect to singleplayer backend.'}
          </div>
        ) : activeTab === 'workspace' ? (
          <RustWorkspaceView />
        ) : activeTab === 'runner' ? (
          <LauncherRunnerView state={state} onStateChange={setState} />
        ) : activeTab === 'config' ? (
          <WorldConfigView state={state} onStateChange={setState} />
        ) : (
          <EmulatorView state={state} onStateChange={setState} />
        )}
      </main>

      <footer className="border-t border-slate-800/80 py-6">
        <div className="max-w-7xl mx-auto px-6 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-2 text-xs text-slate-500">
          <span>2009Scape Singleplayer Rust Workspace</span>
          <span>AGPL-3.0-or-later · Revision 530 RS2 Target</span>
        </div>
      </footer>
    </div>
  );
}
