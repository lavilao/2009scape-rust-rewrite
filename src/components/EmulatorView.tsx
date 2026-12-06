import { useEffect, useState } from 'react';
import { ArrowRightLeft, Axe, Compass, Coins, Network, Pickaxe, Sparkles, Swords } from 'lucide-react';
import {
  levelForXp,
  xpForLevel,
  type EncodedFrameResponse,
  type SingleplayerState,
} from '../types';

interface EmulatorViewProps {
  state: SingleplayerState;
  onStateChange: (next: SingleplayerState) => void;
}

const LOCATIONS = [
  { name: 'Tutorial Island', coords: '2524,5002,0' },
  { name: 'Lumbridge Courtyard', coords: '3222,3218,0' },
  { name: 'Grand Exchange', coords: '3164,3487,0' },
  { name: 'Air Altar', coords: '2841,4829,0' },
];

const GE_CATALOG = [
  { itemId: 1511, name: 'Logs', guide: 24 },
  { itemId: 436, name: 'Copper ore', guide: 55 },
  { itemId: 317, name: 'Raw shrimps', guide: 18 },
  { itemId: 556, name: 'Air rune', guide: 12 },
  { itemId: 4151, name: 'Abyssal whip', guide: 1650000 },
];

export function EmulatorView({ state, onStateChange }: EmulatorViewProps) {
  const [selectedGeItem, setSelectedGeItem] = useState(GE_CATALOG[3]);
  const [offerIsBuy, setOfferIsBuy] = useState(true);
  const [offerPrice, setOfferPrice] = useState(12);
  const [offerQty, setOfferQty] = useState(25);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [packetFrame, setPacketFrame] = useState<EncodedFrameResponse | null>(null);

  useEffect(() => {
    encodeFrame('js5');
  }, []);

  useEffect(() => {
    if (!state.serverRunning) return;
    const timer = setInterval(() => {
      fetch('/api/emulator/action', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type: 'tick' }),
      })
        .then((r) => (r.ok ? r.json() : null))
        .then((next) => {
          if (next) onStateChange(next);
        })
        .catch(() => {});
    }, 1800);
    return () => clearInterval(timer);
  }, [state.serverRunning]);

  async function runAction(payload: Record<string, unknown>) {
    setBusy(true);
    setError(null);
    try {
      const res = await fetch('/api/emulator/action', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.error || 'Action failed');
        return;
      }
      onStateChange(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Network error');
    } finally {
      setBusy(false);
    }
  }

  async function encodeFrame(frameType: 'js5' | 'world_list' | 'login') {
    try {
      const res = await fetch('/api/protocol/encode', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ frameType }),
      });
      if (res.ok) {
        const data = (await res.json()) as EncodedFrameResponse;
        setPacketFrame(data);
      }
    } catch {
      // Ignore transient inspection error
    }
  }

  const featuredSkills = ['Attack', 'Hitpoints', 'Woodcutting', 'Mining', 'Fishing', 'Runecrafting'];
  const totalLevel = Object.values(state.player.skillsXp).reduce(
    (sum, xp) => sum + levelForXp(xp),
    0,
  );

  return (
    <div className="space-y-8">
      <section className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between border-b border-slate-800 pb-6">
        <div className="space-y-2 max-w-3xl">
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-slate-50 text-balance">
            RS2 Revision 530 Singleplayer Simulator
          </h1>
          <p className="text-sm text-slate-400 leading-relaxed">
            Exercises the singleplayer mechanics ported in <span className="font-mono text-slate-200">rs2009-server</span>{' '}
            and <span className="font-mono text-slate-200">rs2009-protocol</span>: 600ms game ticks, RS2
            cumulative XP table, revision 581 Runecrafting bonus runes, local Grand Exchange matching,
            and binary packet serialization.
          </p>
        </div>

        <div className="flex items-center gap-4 text-xs font-mono tabular-nums shrink-0">
          <label className="flex items-center gap-2 cursor-pointer text-slate-300">
            <input
              type="checkbox"
              checked={state.player.isHardcoreIronman}
              onChange={(e) => runAction({ type: 'toggle-hcim', toggleHcim: e.target.checked })}
              className="accent-orange-600"
            />
            <span>HCIM Mode (10x cap)</span>
          </label>
          <span className="text-slate-700">|</span>
          <span className="text-slate-200">XP {state.player.xpRate.toFixed(1)}x</span>
        </div>
      </section>

      {error && (
        <div className="p-4 border border-red-900/70 bg-red-950/30 rounded-lg text-xs text-red-300">
          {error}
        </div>
      )}

      <section className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        <div className="lg:col-span-7 space-y-6">
          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-slate-100">
                  World Coordinates &amp; Skilling Loop
                </h2>
                <p className="text-xs text-slate-400 font-mono tabular-nums mt-0.5">
                  {state.player.locationName} ({state.player.location.x}, {state.player.location.y}, plane{' '}
                  {state.player.location.plane}) · Total Level {totalLevel}
                </p>
              </div>
              <div className="text-xs font-mono tabular-nums text-amber-300 flex items-center gap-1.5">
                <Coins className="w-3.5 h-3.5" />
                <span>{state.player.coins.toLocaleString()} gp</span>
              </div>
            </div>

            <div className="space-y-2">
              <div className="text-xs text-slate-400">Teleport Destination</div>
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                {LOCATIONS.map((loc) => {
                  const active = state.player.locationName === loc.name;
                  return (
                    <button
                      key={loc.name}
                      disabled={busy}
                      onClick={() =>
                        runAction({ type: 'move', locationName: loc.name, coords: loc.coords })
                      }
                      className={`px-3 py-2 text-xs rounded border text-left transition-colors cursor-pointer ${
                        active
                          ? 'border-orange-500 bg-orange-600/15 text-slate-100'
                          : 'border-slate-800 bg-slate-950/60 text-slate-300 hover:border-slate-700'
                      }`}
                    >
                      <div className="font-medium truncate flex items-center gap-1.5">
                        <Compass className="w-3 h-3 text-orange-400 shrink-0" />
                        <span className="truncate">{loc.name}</span>
                      </div>
                      <div className="text-[11px] font-mono text-slate-500 mt-0.5 tabular-nums">
                        {loc.coords}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="space-y-2 pt-2 border-t border-slate-800">
              <div className="text-xs text-slate-400">Execute 1-Tick Skilling Action</div>
              <div className="flex flex-wrap gap-2">
                <button
                  disabled={busy}
                  onClick={() => runAction({ type: 'skill', skill: 'Woodcutting' })}
                  className="px-3.5 py-2 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
                >
                  <Axe className="w-3.5 h-3.5 text-emerald-400" />
                  <span>Chop Tree</span>
                </button>
                <button
                  disabled={busy}
                  onClick={() => runAction({ type: 'skill', skill: 'Mining' })}
                  className="px-3.5 py-2 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
                >
                  <Pickaxe className="w-3.5 h-3.5 text-slate-300" />
                  <span>Mine Copper</span>
                </button>
                <button
                  disabled={busy}
                  onClick={() => runAction({ type: 'skill', skill: 'Runecrafting' })}
                  className="px-3.5 py-2 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
                >
                  <Sparkles className="w-3.5 h-3.5 text-sky-400" />
                  <span>Craft Air Runes (rev 581)</span>
                </button>
                <button
                  disabled={busy}
                  onClick={() => runAction({ type: 'skill', skill: 'Attack' })}
                  className="px-3.5 py-2 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-100 rounded transition-colors flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
                >
                  <Swords className="w-3.5 h-3.5 text-orange-400" />
                  <span>Strike Goblin</span>
                </button>
              </div>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 gap-3 pt-3 border-t border-slate-800">
              {featuredSkills.map((skill) => {
                const xp = state.player.skillsXp[skill] ?? 0;
                const lvl = levelForXp(xp);
                const nextLvlXp = lvl < 99 ? xpForLevel(lvl + 1) : xp;
                return (
                  <div key={skill} className="p-3 bg-slate-950/70 border border-slate-800/80 rounded">
                    <div className="flex items-center justify-between text-xs">
                      <span className="text-slate-300 font-medium">{skill}</span>
                      <span className="font-mono tabular-nums text-orange-400 font-semibold">
                        Lvl {lvl}
                      </span>
                    </div>
                    <div className="text-[11px] font-mono tabular-nums text-slate-500 mt-1">
                      {xp.toLocaleString()} / {nextLvlXp.toLocaleString()} XP
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold text-slate-100">
                Inventory ({state.player.inventory.length}/28 slots)
              </h2>
              <button
                onClick={() => runAction({ type: 'bank-deposit-all' })}
                disabled={busy || state.player.inventory.length === 0}
                className="px-3 py-1.5 text-xs font-medium bg-slate-800 hover:bg-slate-700 disabled:opacity-40 text-slate-200 rounded transition-colors whitespace-nowrap cursor-pointer"
              >
                Deposit All to Bank ({state.player.bank.length})
              </button>
            </div>
            {state.player.inventory.length === 0 ? (
              <p className="text-xs text-slate-500">Inventory is empty. Perform skilling actions above to gather items.</p>
            ) : (
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                {state.player.inventory.map((item) => (
                  <div
                    key={item.itemId}
                    className="px-3 py-2 bg-slate-950/70 border border-slate-800 rounded text-xs"
                  >
                    <div className="text-slate-200 truncate">{item.name}</div>
                    <div className="font-mono tabular-nums text-slate-500 text-[11px]">
                      ID {item.itemId} · x{item.quantity.toLocaleString()}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        <div className="lg:col-span-5 space-y-6">
          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <div className="flex items-center gap-2">
              <ArrowRightLeft className="w-4 h-4 text-orange-500" />
              <h2 className="text-sm font-semibold text-slate-100">Local Grand Exchange</h2>
            </div>

            <div className="grid grid-cols-2 gap-3 text-xs">
              <label className="space-y-1 col-span-2">
                <span className="text-slate-400 block">Item</span>
                <select
                  value={selectedGeItem.itemId}
                  onChange={(e) => {
                    const found = GE_CATALOG.find((i) => i.itemId === Number(e.target.value));
                    if (found) {
                      setSelectedGeItem(found);
                      setOfferPrice(found.guide);
                    }
                  }}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded text-slate-100 font-mono"
                >
                  {GE_CATALOG.map((item) => (
                    <option key={item.itemId} value={item.itemId}>
                      {item.name} (Guide: {item.guide.toLocaleString()} gp)
                    </option>
                  ))}
                </select>
              </label>

              <label className="space-y-1">
                <span className="text-slate-400 block">Unit Price (gp)</span>
                <input
                  type="number"
                  value={offerPrice}
                  onChange={(e) => setOfferPrice(Number(e.target.value))}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded text-slate-100 font-mono tabular-nums"
                />
              </label>

              <label className="space-y-1">
                <span className="text-slate-400 block">Quantity</span>
                <input
                  type="number"
                  value={offerQty}
                  onChange={(e) => setOfferQty(Number(e.target.value))}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded text-slate-100 font-mono tabular-nums"
                />
              </label>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setOfferIsBuy(true)}
                className={`flex-1 py-1.5 text-xs font-medium rounded border cursor-pointer ${
                  offerIsBuy
                    ? 'border-orange-500 bg-orange-600/20 text-slate-100'
                    : 'border-slate-800 bg-slate-950 text-slate-400'
                }`}
              >
                Buy Offer
              </button>
              <button
                type="button"
                onClick={() => setOfferIsBuy(false)}
                className={`flex-1 py-1.5 text-xs font-medium rounded border cursor-pointer ${
                  !offerIsBuy
                    ? 'border-orange-500 bg-orange-600/20 text-slate-100'
                    : 'border-slate-800 bg-slate-950 text-slate-400'
                }`}
              >
                Sell Offer
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() =>
                  runAction({
                    type: 'ge-offer',
                    offer: {
                      itemId: selectedGeItem.itemId,
                      itemName: selectedGeItem.name,
                      isBuy: offerIsBuy,
                      unitPrice: offerPrice,
                      quantity: offerQty,
                    },
                  })
                }
                className="px-4 py-1.5 text-xs font-medium bg-orange-600 hover:bg-orange-500 text-white rounded whitespace-nowrap cursor-pointer"
              >
                Submit Offer
              </button>
            </div>

            <div className="divide-y divide-slate-800/70 max-h-40 overflow-y-auto text-xs border-t border-slate-800 pt-2">
              {state.grandExchange.offers.slice(0, 5).map((offer) => (
                <div key={offer.offerId} className="py-2 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <span className={offer.isBuy ? 'text-emerald-400' : 'text-amber-400'}>
                      {offer.isBuy ? 'BUY' : 'SELL'}
                    </span>{' '}
                    <span className="text-slate-200">{offer.itemName}</span>
                  </div>
                  <div className="font-mono tabular-nums text-slate-400 shrink-0">
                    {offer.completed}/{offer.quantity} @ {offer.unitPrice.toLocaleString()} gp
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div className="border border-slate-800 bg-slate-900/40 rounded-lg p-5 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Network className="w-4 h-4 text-orange-500" />
                <h2 className="text-sm font-semibold text-slate-100">RS2 530 Binary Packet Inspector</h2>
              </div>
            </div>

            <div className="flex flex-wrap gap-1.5">
              <button
                onClick={() => encodeFrame('js5')}
                className="px-2.5 py-1.5 text-xs bg-slate-800 hover:bg-slate-700 text-slate-200 rounded cursor-pointer"
              >
                JS5 (0x0F)
              </button>
              <button
                onClick={() => encodeFrame('login')}
                className="px-2.5 py-1.5 text-xs bg-slate-800 hover:bg-slate-700 text-slate-200 rounded cursor-pointer"
              >
                Login (0x0E)
              </button>
              <button
                onClick={() => encodeFrame('world_list')}
                className="px-2.5 py-1.5 text-xs bg-slate-800 hover:bg-slate-700 text-slate-200 rounded cursor-pointer"
              >
                World List (:43595)
              </button>
            </div>

            {packetFrame && (
              <div className="space-y-3">
                <div className="text-xs text-slate-400 flex items-center justify-between">
                  <span>{packetFrame.frameType}</span>
                  <span className="font-mono tabular-nums text-slate-300">
                    TCP :{packetFrame.port} · {packetFrame.bytes.length} bytes
                  </span>
                </div>
                <pre className="p-3 bg-[#080c12] border border-slate-800 rounded text-[11px] font-mono text-orange-300 break-all whitespace-pre-wrap">
                  {packetFrame.hex}
                </pre>
                <div className="divide-y divide-slate-800/70 text-xs">
                  {packetFrame.fields.map((f) => (
                    <div key={f.name} className="py-1.5 flex items-center justify-between gap-2">
                      <span className="font-mono text-slate-400">
                        {f.name} <span className="text-slate-600">({f.type})</span>
                      </span>
                      <span className="font-mono text-slate-200 truncate">{f.value}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
