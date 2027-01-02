#!/usr/bin/env python3
"""Fetch selected original HUD sprites and action effects using HTTP Range.

Requires a trusted local Git checkout of 2009Scape, including its LFS pointers.
Only indexes 3, 4, 8, 2, 10, 13, 18, 19, 20 and 255 and their selected sectors are requested. The sparse
dat2 output contains holes for all other sectors. No full dat2 is downloaded.
"""

import argparse
import bz2
import gzip
import hashlib
import importlib.util
import json
import re
import struct
import subprocess
import urllib.request
from pathlib import Path

REVISION = '88f3482b0f86f9d8e22bab6172950c664d512d33'
BATCH_URL = 'https://gitlab.com/2009scape/2009scape.git/info/lfs/objects/batch'
HUD = [169, 423, 494, 907, 1017, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025, 1129, 1130, 1186,
       1197, 1198, 1200, 1206, 1208, 1209, 1244, 1245, 1457]
# Named non-musical effects used by doors, configured weapon attacks, gathering
# and cooking. These are oscillator definitions from index 4.
EFFECTS = [60, 62, 66, 67, 70, 71, 395, 1316, 1320, 1323, 1332,
           2500, 2503, 2504, 2508, 2517, 2520, 2537, 2545, 2547, 2555,
           2566, 2577, 2597, 2700, 2704, 2714, 2715, 2720, 2734,
           3037, 3038, 3039, 3040, 3041, 3042,
           3220, 3221, 3222, 3223, 3224, 3225, 3731, 3846,
           4990, 4991, 4992, 4993, 4994, 4995]


def pointer(checkout, filename):
    text = subprocess.check_output(
        ['git', '-C', str(checkout), 'show',
         f'{REVISION}:Server/data/cache/{filename}'], text=True)
    oid = re.search(r'^oid sha256:([0-9a-f]{64})$', text, re.M).group(1)
    size = int(re.search(r'^size ([0-9]+)$', text, re.M).group(1))
    return {'oid': oid, 'size': size}


def read_range(obj, first, last):
    action = obj['actions']['download']
    headers = dict(action.get('header', {}))
    headers['Range'] = f'bytes={first}-{last}'
    request = urllib.request.Request(action['href'], headers=headers)
    with urllib.request.urlopen(request, timeout=40) as response:
        expected = f'bytes {first}-{last}/{obj["size"]}'
        if response.status != 206 or response.headers.get('Content-Range') != expected:
            raise ValueError('Server did not honor HTTP Range, response was closed')
        data = response.read(last - first + 2)
        if len(data) != last - first + 1:
            raise ValueError('Incorrect HTTP Range response length')
        return data


def decompress(data):
    kind = data[0]
    length = int.from_bytes(data[1:5], 'big')
    if kind == 0:
        return data[5:5 + length]
    compressed = data[9:9 + length]
    if kind == 1:
        result = bz2.decompress(b'BZh1' + compressed)
    elif kind == 2:
        result = gzip.decompress(compressed)
    else:
        raise ValueError(f'Unexpected container compression {kind}')
    if len(result) != int.from_bytes(data[5:9], 'big'):
        raise ValueError('Incorrect decompressed container length')
    return result


def selection(sprite_groups=None, effect_groups=None, sequence_ids=None, npc_ids=None, bas=False, chat=False, item_ids=None):
    if sum(value is not None for value in (sprite_groups, effect_groups, sequence_ids, npc_ids, item_ids)) + bool(bas) + bool(chat) > 1:
        raise ValueError('Select one of sprites, non-musical effects, sequences, NPC definitions, BAS metadata, the chat dictionary or item definitions')
    if item_ids is not None:
        if not item_ids or any(not 0 <= item <= 65535 for item in item_ids):
            raise ValueError('Item ID must fit an unsigned short')
        groups = dict.fromkeys(item >> 8 for item in item_ids)
        return [19, 255], [(255, 19)] + [(19, group) for group in groups]
    if chat:
        # Resolve the dictionary by name only after reading this reference table.
        return [10, 255], [(255, 10)]
    if bas:
        return [2, 255], [(255, 2), (2, 32)]
    if npc_ids is not None:
        if not npc_ids or any(not 0 <= npc <= 65535 for npc in npc_ids):
            raise ValueError('NPC ID must fit an unsigned short')
        groups = dict.fromkeys(npc >> 7 for npc in npc_ids)
        return [18, 255], [(255, 18)] + [(18, group) for group in groups]
    if sequence_ids is not None:
        if not sequence_ids or any(not 0 <= sequence <= 65535 for sequence in sequence_ids):
            raise ValueError('Sequence ID must fit an unsigned short')
        groups = dict.fromkeys(sequence >> 7 for sequence in sequence_ids)
        return [20, 255], [(255, 20)] + [(20, group) for group in groups]
    if effect_groups is not None:
        if not effect_groups or any(not 0 <= group <= 65535 for group in effect_groups):
            raise ValueError('Effect group must fit the cache sector header')
        return [4, 255], [(255, 4)] + [(4, group) for group in dict.fromkeys(effect_groups)]
    if sprite_groups is not None:
        if not sprite_groups or any(not 0 <= group <= 65535 for group in sprite_groups):
            raise ValueError('Sprite group must fit the cache sector header')
        return [8, 255], [(255, 8)] + [(8, group) for group in dict.fromkeys(sprite_groups)]
    selected = [(255, group) for group in (3, 4, 8, 13)]
    selected += [(3, 548), (13, 494)]
    selected += [(8, group) for group in HUD] + [(4, group) for group in EFFECTS]
    return [3, 4, 8, 13, 255], selected


def chat_group(data):
    spec = importlib.util.spec_from_file_location(
        'maps_reference', Path(__file__).with_name('cache-maps-fetch.py'))
    reference = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(reference)
    table = reference.reference_table(data)
    return chat_group_from_table(table, reference.name_hash('huffman'))


def chat_group_from_table(table, name_hash):
    matches = [entry for entry in table['groups'] if entry['name_hash'] == name_hash]
    if len(matches) != 1 or matches[0]['files'] != 1:
        raise ValueError('Expected one named huffman group containing one file')
    return matches[0]['group']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path)
    parser.add_argument('output', type=Path)
    specific = parser.add_mutually_exclusive_group()
    specific.add_argument('--sprites', type=int, nargs='+',
                        help='fetch only these index-8 groups and their reference table')
    specific.add_argument('--effects', type=int, nargs='+',
                          help='fetch only these non-musical index-4 effects and their reference table')
    specific.add_argument('--sequences', type=int, nargs='+',
                          help='fetch index-20 metadata groups containing these animation IDs')
    specific.add_argument('--npc-definitions', type=int, nargs='+',
                        help='fetch only index-18 metadata groups containing these NPC IDs')
    specific.add_argument('--base-animation-sets', action='store_true',
                          help='fetch only index-2 group-32 BAS metadata and its reference table')
    specific.add_argument('--chat-dictionary', action='store_true',
                          help='fetch the named index-10 huffman group and its reference table only')
    specific.add_argument('--item-definitions', type=int, nargs='+',
                          help='fetch only index-19 metadata groups containing these item IDs')
    args = parser.parse_args()
    indexes, selected = selection(args.sprites, args.effects, args.sequences, args.npc_definitions, args.base_animation_sets, args.chat_dictionary, args.item_definitions)
    args.output.mkdir(parents=True, exist_ok=True)
    files = ['main_file_cache.dat2'] + [f'main_file_cache.idx{i}' for i in indexes]
    pointers = {name: pointer(args.checkout, name) for name in files}
    request = urllib.request.Request(
        BATCH_URL, data=json.dumps({'operation': 'download', 'transfers': ['basic'],
                                  'objects': list(pointers.values())}).encode(),
        headers={'Accept': 'application/vnd.git-lfs+json',
                 'Content-Type': 'application/vnd.git-lfs+json'})
    with urllib.request.urlopen(request, timeout=40) as response:
        objects = {obj['oid']: obj for obj in json.load(response)['objects']}
    for obj in objects.values():
        if 'error' in obj:
            raise ValueError(f'LFS object unavailable {obj["error"]}')
    for name in files[1:]:
        obj = objects[pointers[name]['oid']]
        path = args.output / name
        data = path.read_bytes() if path.exists() else read_range(obj, 0, obj['size'] - 1)
        if hashlib.sha256(data).hexdigest() != obj['oid']:
            raise ValueError(f'Incorrect index hash for {name}')
        path.write_bytes(data)

    dat2 = objects[pointers[files[0]]['oid']]
    sparse_path = args.output / files[0]
    sparse_path.touch(exist_ok=True)
    records = []
    for index, group in selected:
        idx = (args.output / f'main_file_cache.idx{index}').read_bytes()
        entry = idx[group * 6:group * 6 + 6]
        size = int.from_bytes(entry[:3], 'big')
        sector = int.from_bytes(entry[3:], 'big')
        if not size or not sector:
            raise ValueError(f'Missing index {index} group {group}')
        container = bytearray()
        sectors = []
        while len(container) < size:
            if sector in sectors or not 0 < sector * 520 < dat2['size']:
                raise ValueError('Invalid sector chain')
            sectors.append(sector)
            path = args.output / f'sector-{sector}.bin'
            block = path.read_bytes() if path.exists() else read_range(
                dat2, sector * 520, sector * 520 + 519)
            if len(block) != 520 or struct.unpack('>HH', block[:4]) != (group, len(sectors) - 1) or block[7] != index:
                raise ValueError(f'Invalid sector header for index {index} group {group}')
            path.write_bytes(block)
            with sparse_path.open('r+b') as sparse:
                sparse.seek(sector * 520)
                sparse.write(block)
            container.extend(block[8:8 + min(size - len(container), 512)])
            sector = int.from_bytes(block[4:7], 'big')
        raw = decompress(bytes(container))
        if args.chat_dictionary and (index, group) == (255, 10):
            selected.append((10, chat_group(raw)))
        (args.output / f'index-{index}-group-{group}.bin').write_bytes(raw)
        if index == 4:
            effects = args.output / 'effects'
            effects.mkdir(exist_ok=True)
            (effects / f'cache-{group}.sfx').write_bytes(raw)
        records.append({'index': index, 'group': group, 'sectors': sectors,
                        'container_bytes': size, 'decoded_bytes': len(raw),
                        'sha256': hashlib.sha256(raw).hexdigest()})
        print(f'Extracted index {index}, group {group}, {len(raw)} bytes', flush=True)
    manifest = {'revision': REVISION, 'pointers': pointers, 'groups': records,
                'downloaded_sector_bytes': 520 * len({s for r in records for s in r['sectors']})}
    (args.output / 'selected-manifest.json').write_text(json.dumps(manifest, indent=2))
    print(f'Total selected dat2 bytes {manifest["downloaded_sector_bytes"]}')


if __name__ == '__main__':
    main()
