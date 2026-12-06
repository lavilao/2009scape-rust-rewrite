import { useEffect, useMemo, useState } from 'react';
import { Check, Copy, FileCode2, FolderTree, Terminal } from 'lucide-react';
import type { RustFileMeta } from '../types';

interface MigrationRow {
  original: string;
  rustTarget: string;
  responsibility: string;
}

const MIGRATION_MAP: MigrationRow[] = [
  {
    original: 'launch.sh / launch.bat',
    rustTarget: 'crates/rs2009-launcher/src/main.rs',
    responsibility: 'Port preflight probes, space-in-path validation, process supervision, Ctrl+C shutdown',
  },
  {
    original: 'run-linux.sh',
    rustTarget: 'rs2009-launcher (init-db, reset-db, grant-admin)',
    responsibility: 'First-run data bootstrap, cache sync to ~/.runite_rs/runescape, admin promotion',
  },
  {
    original: 'game/config.json & worldprops/default.conf',
    rustTarget: 'crates/rs2009-config/src/lib.rs',
    responsibility: 'Typed INI/JSON parsing, @data path interpolation, XP rate ceiling checks (5.0x / 10.0x)',
  },
  {
    original: 'game/server.jar (Netty / Codec)',
    rustTarget: 'crates/rs2009-protocol/src/lib.rs',
    responsibility: 'Big-endian PacketReader/Writer, ISAAC cipher, JS5 rev 530 handshake, World List serializer',
  },
  {
    original: 'game/server.jar (World Loop & GE)',
    rustTarget: 'crates/rs2009-server/src/lib.rs',
    responsibility: 'Async Tokio 600ms tick loop, RS2 XP curve, rev 581 Runecrafting, player saves, GE DB',
  },
];

export function RustWorkspaceView() {
  const [files, setFiles] = useState<RustFileMeta[]>([]);
  const [selectedPath, setSelectedPath] = useState<string>('crates/rs2009-launcher/src/main.rs');
  const [fileContent, setFileContent] = useState<string>('');
  const [loadingList, setLoadingList] = useState(true);
  const [loadingFile, setLoadingFile] = useState(false);
  const [crateFilter, setCrateFilter] = useState<string>('all');
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoadingList(true);
    fetch('/api/rust/files')
      .then((res) => {
        if (!res.ok) throw new Error('Failed to load Rust workspace index');
        return res.json();
      })
      .then((data: { files: RustFileMeta[] }) => {
        if (cancelled) return;
        setFiles(data.files);
        if (
          data.files.length > 0 &&
          !data.files.some((f) => f.path === selectedPath)
        ) {
          setSelectedPath(data.files[0].path);
        }
      })
      .catch((err: Error) => {
        if (!cancelled) setError(err.message);
      })
      .finally(() => {
        if (!cancelled) setLoadingList(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!selectedPath) return;
    let cancelled = false;
    setLoadingFile(true);
    setError(null);
    fetch(`/api/rust/file?path=${encodeURIComponent(selectedPath)}`)
      .then((res) => {
        if (!res.ok) throw new Error(`Unable to read ${selectedPath}`);
        return res.json();
      })
      .then((data: { content: string }) => {
        if (!cancelled) setFileContent(data.content);
      })
      .catch((err: Error) => {
        if (!cancelled) setError(err.message);
      })
      .finally(() => {
        if (!cancelled) setLoadingFile(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedPath]);

  const crates = useMemo(() => {
    const set = new Set<string>(files.map((f) => f.crate));
    return ['all', ...Array.from(set).sort()];
  }, [files]);

  const filteredFiles = useMemo(() => {
    if (crateFilter === 'all') return files;
    return files.filter((f) => f.crate === crateFilter);
  }, [files, crateFilter]);

  const totalLines = useMemo(
    () => files.reduce((acc, f) => acc + f.lines, 0),
    [files],
  );

  const selectedMeta = files.find((f) => f.path === selectedPath);

  function handleCopy() {
    if (!fileContent) return;
    navigator.clipboard?.writeText(fileContent);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  }

  return (
    <div className="space-y-8">
      <section className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between border-b border-slate-800 pb-6">
        <div className="space-y-2 max-w-3xl">
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-slate-50 text-balance">
            2009Scape Singleplayer Cargo Workspace
          </h1>
          <p className="text-sm text-slate-400 leading-relaxed">
            Native Rust rewrite of the 2009Scape Singleplayer distribution across four workspace crates.
            This container hosts the Express/React workbench without a local rustc toolchain; download the
            crate archive to compile and execute natively with Cargo.
          </p>
        </div>
        <div className="flex items-center gap-6 text-xs text-slate-400 font-mono tabular-nums shrink-0">
          <div>
            <span className="text-slate-500">Crates</span>{' '}
            <span className="text-slate-100 font-medium">4</span>
          </div>
          <span aria-hidden="true" className="text-slate-700">/</span>
          <div>
            <span className="text-slate-500">Files</span>{' '}
            <span className="text-slate-100 font-medium">{files.length}</span>
          </div>
          <span aria-hidden="true" className="text-slate-700">/</span>
          <div>
            <span className="text-slate-500">Lines</span>{' '}
            <span className="text-slate-100 font-medium">{totalLines.toLocaleString()}</span>
          </div>
        </div>
      </section>

      <section className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        <aside className="lg:col-span-4 border border-slate-800 bg-slate-900/60 rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-sm font-medium text-slate-200">
              <FolderTree className="w-4 h-4 text-orange-500 shrink-0" />
              <span>Workspace Files</span>
            </div>
            <span className="text-xs text-slate-400 font-mono tabular-nums">
              {filteredFiles.length} shown
            </span>
          </div>

          <div className="p-2 border-b border-slate-800 flex flex-wrap gap-1 bg-slate-950/40">
            {crates.map((crateName) => (
              <button
                key={crateName}
                onClick={() => setCrateFilter(crateName)}
                className={`px-2.5 py-1 text-xs rounded transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                  crateFilter === crateName
                    ? 'bg-orange-600 text-white font-medium'
                    : 'text-slate-400 hover:text-slate-100 hover:bg-slate-800/70'
                }`}
              >
                {crateName}
              </button>
            ))}
          </div>

          <div className="divide-y divide-slate-800/60 max-h-[520px] overflow-y-auto">
            {loadingList ? (
              <div className="p-4 text-xs text-slate-400">Loading workspace files...</div>
            ) : filteredFiles.length === 0 ? (
              <div className="p-4 text-xs text-slate-400">No files match this crate filter.</div>
            ) : (
              filteredFiles.map((file) => {
                const isActive = file.path === selectedPath;
                return (
                  <button
                    key={file.path}
                    onClick={() => setSelectedPath(file.path)}
                    className={`w-full text-left px-4 py-2.5 flex items-center justify-between gap-3 transition-colors cursor-pointer ${
                      isActive
                        ? 'bg-slate-800/90 text-slate-50'
                        : 'text-slate-300 hover:bg-slate-800/40'
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="text-xs font-mono truncate">{file.path}</div>
                      <div className="text-[11px] text-slate-500 mt-0.5 font-mono tabular-nums">
                        {file.crate} · {file.lines} lines · {(file.size / 1024).toFixed(1)} KB
                      </div>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </aside>

        <div className="lg:col-span-8 border border-slate-800 bg-slate-900/60 rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between gap-4">
            <div className="flex items-center gap-2 min-w-0">
              <FileCode2 className="w-4 h-4 text-orange-500 shrink-0" />
              <span className="text-xs font-mono text-slate-200 truncate">
                rust/{selectedPath}
              </span>
              {selectedMeta && (
                <span className="hidden sm:inline text-xs text-slate-500 font-mono tabular-nums shrink-0">
                  · {selectedMeta.lines} lines
                </span>
              )}
            </div>
            <button
              onClick={handleCopy}
              disabled={!fileContent}
              className="px-3 py-1.5 text-xs font-medium text-slate-200 bg-slate-800 hover:bg-slate-700 disabled:opacity-40 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
              <span>{copied ? 'Copied' : 'Copy Source'}</span>
            </button>
          </div>

          {error && (
            <div className="p-4 text-xs text-red-400 bg-red-950/30 border-b border-red-900/50">
              {error}
            </div>
          )}

          <div className="bg-[#080c12] max-h-[560px] overflow-auto">
            {loadingFile ? (
              <div className="p-6 text-xs text-slate-400 font-mono">Reading source file...</div>
            ) : (
              <pre className="p-4 text-xs leading-relaxed font-mono text-slate-200 overflow-x-auto">
                <code>{fileContent}</code>
              </pre>
            )}
          </div>
        </div>
      </section>

      <section className="grid grid-cols-1 lg:grid-cols-12 gap-6 pt-2">
        <div className="lg:col-span-8 border border-slate-800 bg-slate-900/40 rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b border-slate-800">
            <h2 className="text-sm font-semibold text-slate-100">
              GitLab Source to Rust Crate Mapping
            </h2>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-xs">
              <thead>
                <tr className="border-b border-slate-800 text-slate-400">
                  <th className="py-2.5 px-4 font-medium">Original Singleplayer Component</th>
                  <th className="py-2.5 px-4 font-medium">Rust Target</th>
                  <th className="py-2.5 px-4 font-medium">Rewritten Behavior</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70 text-slate-300">
                {MIGRATION_MAP.map((row) => (
                  <tr key={row.original} className="hover:bg-slate-800/30">
                    <td className="py-2.5 px-4 font-mono text-slate-200 whitespace-nowrap">{row.original}</td>
                    <td className="py-2.5 px-4 font-mono text-orange-400 whitespace-nowrap">{row.rustTarget}</td>
                    <td className="py-2.5 px-4 text-slate-400">{row.responsibility}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        <div className="lg:col-span-4 border border-slate-800 bg-slate-900/40 rounded-lg p-4 space-y-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-slate-100">
            <Terminal className="w-4 h-4 text-orange-500" />
            <span>Local Cargo Build Commands</span>
          </div>
          <p className="text-xs text-slate-400 leading-relaxed">
            Extract the downloaded archive on a machine with Rust 1.75+ and run the workspace test suite or launcher binary:
          </p>
          <pre className="p-3 bg-[#080c12] border border-slate-800 rounded text-[11px] font-mono text-slate-200 overflow-x-auto leading-relaxed">
{`tar -xzf 2009scape-singleplayer-rust.tar.gz
cd 2009scape-singleplayer-rust
cargo test --workspace
cargo run -p rs2009-launcher -- validate-config
cargo run -p rs2009-launcher -- run --embedded-server`}
          </pre>
        </div>
      </section>
    </div>
  );
}
