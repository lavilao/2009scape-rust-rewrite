#!/usr/bin/env python3
"""Audit combat sound IDs using local original Java source files, without audio."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess

REVISION = '88f3482b0f86f9d8e22bab6172950c664d512d33'
PREFIX = 'Server/src/main/content/global/skill/magic/'
CLASSES = ['modern/'+name+'.java' for name in ['AirSpell', 'WaterSpell', 'EarthSpell', 'FireSpell', 'BindSpell', 'CurseSpells']]+['ancient/'+name+'Spells.java' for name in ['Blood', 'Ice', 'Smoke', 'Shadow']]
SOURCE_SHA256 = {
    "ancient/BloodSpells.java": "c4e7e1c2946e815e3b18e654230f0055ff2e543a105eae611c40325e9a876af8",
    "ancient/IceSpells.java": "9b9c1f2a02ff6b582a734842def694d4f7cc2ce2f76ab8c5405addc55bb6df11",
    "ancient/ShadowSpells.java": "f59c6d43064ce6a4d9a3b995e8e7f1d7373dd7f074f7169226a57cc17ea2cdae",
    "ancient/SmokeSpells.java": "2695b4fbc9f75d0e67d645bb6ed486cdf3ba81bec0363c01f606e3258cd16529",
    "modern/AirSpell.java": "214a94a1a893daf10dd54169d85205a678c88b7123ad481b8c2e3843a15f5e5c",
    "modern/BindSpell.java": "217153c27f89cdc4890820ba3e5920bf17823910bb1d12c92b1409484b4c55d3",
    "modern/CurseSpells.java": "0d5e6a8bb656774b1c73205a319d59ad031dc3b11e1b464f796cd5eec01c9812",
    "modern/EarthSpell.java": "ac1cbc4abead2886b341e79e8e957150982bcf612d1b7dc2aaa0af376a6b548f",
    "modern/FireSpell.java": "c274482bab083eb2748d1e58f057f573d01bef5979debbcc9cdac4f2c41b0529",
    "modern/WaterSpell.java": "22ef9c4c9d7644464299234907462029de524aed9e0aab9e00b0617a6ffe7c80",
}
REGISTER = re.compile(r'new \w+\(SpellType\.([A-Z_]+),\s*\d+,\s*[\d.]+,\s*(Sounds\.[A-Z0-9_]+|\d+)(?:,\s*(Sounds\.[A-Z0-9_]+|\d+))?')


def reference_pairs(checkout):
    pairs = {}
    for filename in CLASSES:
        extracted = checkout/filename
        if extracted.is_file():
            raw = extracted.read_bytes()
        else:
            raw = subprocess.check_output(['git', '-C', str(checkout), 'show', f'{REVISION}:{PREFIX}{filename}'])
        if hashlib.sha256(raw).hexdigest() != SOURCE_SHA256[filename]:
            raise ValueError(f'Reference hash changed for {filename}')
        source = raw.decode('utf-8')
        family = Path(filename).stem.replace('Spells', '').replace('Spell', '')
        elemental = family in ['Air', 'Water', 'Earth', 'Fire']
        if elemental and 'sound, sound + 1,' not in source:
            raise ValueError('Unexpected elemental constructor')
        if family == 'Ice' and 'Sounds.ICE_CAST_171, impactSound,' not in source:
            raise ValueError('Unexpected ice constructor')
        for line in source.splitlines():
            if '.register(' not in line:
                continue
            match = REGISTER.search(line)
            if match is None:
                raise ValueError(f'Unrecognized registration in {filename}')
            tier, cast, impact = match.groups()
            def number(token):
                return int(token.rsplit('_', 1)[-1])
            if elemental:
                values = number(cast), number(cast)+1
            elif family == 'Ice':
                values = 171, number(cast)
            else:
                values = number(cast), number(impact)
            prefix = '' if family in ['Bind', 'Curse'] else ('Wind' if family == 'Air' else family)+' '
            name = prefix+tier.title()
            if name in pairs:
                raise ValueError(f'Duplicate spell {name}')
            pairs[name] = values
    if len(pairs) != 41:
        raise ValueError(f'Expected 41 original combat spells, found {len(pairs)}')
    return pairs


def audit(checkout, repository):
    expected = reference_pairs(checkout)
    server = (repository/'rust/crates/rs2009-server/src/world/magic.rs').read_text()
    section = server[server.index('pub(super) fn combat_audio('):server.index('pub(super) fn impact(')]
    rows = re.findall(r'"([^"]+)"\s*=>\s*\((\d+),\s*(\d+)\)', section)
    actual = {name: (int(cast), int(impact)) for name, cast, impact in rows}
    catalogue = (repository/'rust/crates/rs2009-protocol/src/magic.rs').read_text()
    shipped = set(re.findall(r'spell!\([^,]+,\s*"([^"]+)"[^\n]+Attack\(', catalogue))
    if set(actual) != shipped or len(rows) != len(actual):
        raise ValueError('Native entries do not cover each shipped combat spell exactly once')
    if actual != expected:
        changed = sorted(name for name in set(actual)|set(expected) if actual.get(name) != expected.get(name))
        raise ValueError(f'Original source differs for {changed}')
    print(f'Matched {len(actual)} combat spell cast/impact pairs at {REVISION}. No audio assets read.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path, help='pinned git checkout or extracted magic source directory')
    parser.add_argument('--repository', type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    audit(args.checkout, args.repository)
