#!/usr/bin/env python3
"""Reproduce/audit NPC combat metadata from pinned local source, without audio assets."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

REVISION = '88f3482b0f86f9d8e22bab6172950c664d512d33'
SOURCE = 'Server/data/configs/npc_configs.json'
SHA256 = 'ebcfda9d783cc0a315ec299dec2e34b1d9fdee5224be434040c2a5f5fc83b5c2'
FIELDS = ['melee_animation', 'range_animation', 'magic_animation', 'defence_animation', 'death_animation']


def extract(raw):
    if hashlib.sha256(raw).hexdigest() != SHA256:
        raise ValueError('Pinned NPC source SHA256 mismatch')
    rows = json.loads(raw)
    result = []
    ids = set()
    for row in rows:
        npc_id = int(row['id'])
        if npc_id in ids:
            raise ValueError('Duplicate NPC id')
        ids.add(npc_id)
        audio = row.get('combat_audio')
        sounds = list(map(int, audio.split(','))) if audio not in (None, '', 'null') else None
        if sounds is not None and (len(sounds) != 3 or any(not 0 <= n < 65535 for n in sounds)):
            raise ValueError('Invalid audio triple')
        animations = [int(row[f]) if row.get(f) not in (None, '', 'null') else None for f in FIELDS]
        if not 0 <= npc_id < 65535 or any(n is not None and not 0 <= n < 65535 for n in animations):
            raise ValueError('Invalid NPC/animation id')
        result.append([npc_id, sounds, *animations])
    if len(result) != 8033:
        raise ValueError('Expected all 8033 original NPC ids')
    return sorted(result)


def encoded(rows):
    return '[\n' + ',\n'.join(json.dumps(r, separators=(',', ':')) for r in rows) + '\n]\n'


def read_source(source):
    if source.is_file():
        return source.read_bytes()
    extracted = source/'npc_configs.json'
    if extracted.is_file():
        return extracted.read_bytes()
    return subprocess.check_output(['git', '-C', str(source), 'show', f'{REVISION}:{SOURCE}'])


def audit(source, target, write=False):
    rows = extract(read_source(source))
    expected = encoded(rows)
    if write:
        target.write_text(expected)
    elif target.read_text() != expected:
        raise ValueError('NPC metadata differs from complete pinned extraction')
    audio = [r[1] for r in rows if r[1] is not None]
    print(f'Matched {len(rows)} NPCs, {len(audio)} triples, {sum(any(a) for a in audio)} active triples, '
          f'{len({v for a in audio for v in a if v})} effects. Source SHA256 {SHA256}. No audio assets read.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='Pinned local git repo, extracted directory, or original JSON')
    parser.add_argument('--target', type=Path, default=Path(__file__).resolve().parents[1]/'crates/rs2009-protocol/src/npc_combat_data.json')
    parser.add_argument('--write', action='store_true', help='Regenerate metadata')
    args = parser.parse_args()
    audit(args.source, args.target, args.write)
