#!/usr/bin/env python3
"""Fetch ONLY explicitly selected revision-530 map squares into a sparse cache.

No default regions, audio indexes, full dat2 transfer, or key discovery.
See docs/selected-map-reference.md for provenance and acceptance limitations.
"""

import argparse
import bz2
import hashlib
import importlib.util
import json
import os
import re
import struct
import subprocess
import urllib.parse
import urllib.request
import zlib
from pathlib import Path

# Reuse the existing pre-body HTTP Range guard without changing its CLI.
SPEC = importlib.util.spec_from_file_location(
    'selected_cache_fetch', Path(__file__).with_name('cache-hud-effects-fetch.py'))
FETCH = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(FETCH)
REVISION = FETCH.REVISION
API = 'https://gitlab.com/api/v4/projects/2009scape%2F2009scape/repository/files/'
FILES = ('main_file_cache.dat2', 'main_file_cache.idx5', 'main_file_cache.idx255')
MAX_GROUP_BYTES = 4 * 1024 * 1024


def parse_pointer(text):
    match = re.fullmatch(
        r'version https://git-lfs.github.com/spec/v1\noid sha256:([0-9a-f]{64})\n'
        r'size ([1-9][0-9]*)\n?', text)
    if not match:
        raise ValueError('Expected a small, pinned Git LFS pointer')
    return {'oid': match[1], 'size': int(match[2])}


def pointer(filename, checkout=None, *, allowed_files=FILES):
    if filename not in allowed_files or filename not in (*FILES, 'main_file_cache.idx16'):
        raise ValueError('Pointer filename is outside the explicit selection')
    source = f'Server/data/cache/{filename}'
    if checkout is not None:
        # Missing blobs must not trigger a lazy Git fetch or LFS smudge.
        data = subprocess.check_output(
            ['git', '-C', str(checkout), 'show', f'{REVISION}:{source}'],
            env={**os.environ, 'GIT_NO_LAZY_FETCH': '1'})
    else:
        url = API + urllib.parse.quote(source, safe='') + f'/raw?ref={REVISION}'
        with urllib.request.urlopen(url, timeout=40) as response:
            data = response.read(1025)
    if len(data) > 1024:
        raise ValueError('Refusing non-pointer source content')
    return parse_pointer(data.decode('ascii'))


def lfs_objects(pointers):
    request = urllib.request.Request(
        FETCH.BATCH_URL,
        data=json.dumps({'operation': 'download', 'transfers': ['basic'],
                         'objects': list(pointers.values())}).encode(),
        headers={'Accept': 'application/vnd.git-lfs+json',
                 'Content-Type': 'application/vnd.git-lfs+json'})
    with urllib.request.urlopen(request, timeout=40) as response:
        batch = json.loads(response.read(128 * 1024 + 1))
    objects = {obj['oid']: obj for obj in batch['objects']}
    if set(objects) != {p['oid'] for p in pointers.values()}:
        raise ValueError('LFS batch did not return exactly the requested objects')
    for p in pointers.values():
        obj = objects[p['oid']]
        if 'error' in obj or obj['size'] != p['size']:
            raise ValueError('LFS object unavailable or size differs from pinned pointer')
    return objects


def name_hash(name):
    value = 0
    for byte in name.lower().encode('ascii'):
        value = (value * 31 + byte) & 0xffffffff
    return value


class Reader:
    def __init__(self, data):
        self.data, self.pos = data, 0

    def take(self, count):
        if count < 0 or self.pos + count > len(self.data):
            raise ValueError('Truncated map reference table')
        result = self.data[self.pos:self.pos + count]
        self.pos += count
        return result

    def uint(self, count):
        return int.from_bytes(self.take(count), 'big')

    def main(self, version):
        first = self.uint(2)
        if version == 7 and first & 0x8000:
            return ((first & 0x7fff) << 16) | self.uint(2)
        return first


def reference_table(data, *, require_names=True, include_sub_ids=False):
    """Decode JS5 v5/6/7 metadata; maps still require names by default."""
    reader = Reader(data)
    version = reader.uint(1)
    if version not in (5, 6, 7):
        raise ValueError('Unsupported map reference table version')
    revision = reader.uint(4) if version >= 6 else None
    flags = reader.uint(1)
    if flags not in (0, 1, 2, 3) or (require_names and not flags & 1):
        raise ValueError('A named map reference table with supported flags is required')
    count = reader.main(version)
    if not 0 < count <= 65536:
        raise ValueError('Invalid map group count')
    ids, group = [], 0
    for i in range(count):
        delta = reader.main(version)
        group += delta
        if group > 65535 or (i and delta == 0):
            raise ValueError('Invalid or duplicate map group ID')
        ids.append(group)
    names = [reader.uint(4) for _ in ids] if flags & 1 else [None] * count
    crcs = [reader.uint(4) for _ in ids]
    if flags & 2:
        reader.take(count * 64)
    revisions = [reader.uint(4) for _ in ids]
    counts = [reader.main(version) for _ in ids]
    sub_ids = []
    for size in counts:
        if size > 65536:
            raise ValueError('Invalid map file count')
        sub_id = 0
        subs = []
        for i in range(size):
            delta = reader.main(version)
            sub_id += delta
            if sub_id > 65535 or (i and delta == 0):
                raise ValueError('Invalid map sub-file ID')
            subs.append(sub_id)
        sub_ids.append(subs)
    if flags & 1:
        reader.take(sum(counts) * 4)
    if reader.pos != len(data):
        raise ValueError('Trailing map reference table data')
    result = {'version': version, 'revision': revision, 'flags': flags,
            'groups': [dict(group=g, name_hash=n, crc32=c, revision=r, files=s)
                       for g, n, c, r, s in zip(ids, names, crcs, revisions, counts)]}
    if include_sub_ids:
        for entry, subs in zip(result['groups'], sub_ids):
            entry['sub_ids'] = subs
    return result


def region(value):
    match = re.fullmatch(r'([0-9]{1,3})[,_]([0-9]{1,3})', value)
    if not match or any(int(v) > 255 for v in match.groups()):
        raise argparse.ArgumentTypeError('Use RX,RY (or RX_RY), coordinates 0..255')
    return tuple(map(int, match.groups()))


def map_selection(table, regions):
    if not regions:
        raise ValueError('Select at least one map square explicitly')
    by_hash = {}
    for entry in table['groups']:
        by_hash.setdefault(entry['name_hash'], []).append(entry)
    selected = []
    for rx, ry in dict.fromkeys(regions):
        if not (0 <= rx <= 255 and 0 <= ry <= 255):
            raise ValueError('Map square coordinates must be 0..255')
        for prefix in ('m', 'l'):
            name = f'{prefix}{rx}_{ry}'
            matches = by_hash.get(name_hash(name), [])
            if len(matches) != 1 or matches[0]['files'] != 1:
                raise ValueError(f'Missing, ambiguous or multi-file map archive {name}')
            selected.append({**matches[0], 'index': 5, 'name': name, 'region': [rx, ry]})
    if len({entry['group'] for entry in selected}) != len(selected):
        raise ValueError('Selected map names alias the same group')
    return selected


def index_entry(data, group):
    entry = data[group * 6:group * 6 + 6]
    if len(entry) != 6:
        raise ValueError(f'Missing index entry for group {group}')
    size, sector = int.from_bytes(entry[:3], 'big'), int.from_bytes(entry[3:], 'big')
    if not 0 < size <= MAX_GROUP_BYTES or sector == 0:
        raise ValueError(f'Missing or oversized group {group}')
    return size, sector


def read_group(dat2, index, group, entry, fetch, *, allowed=None):
    """Check each selected header before following its next-sector pointer."""
    permitted = index == 5 or (index, group) == (255, 5)
    if allowed is not None:
        permitted = ((index == 5 or (index == 16 and 0 <= group <= 255)
                      or (index, group) in ((255, 5), (255, 16)))
                     and (index, group) in allowed)
    if not permitted or not 0 <= group <= 65535:
        raise ValueError('Only map archives and reference table 255:5 are allowed')
    size, sector = entry
    if not 0 < size <= MAX_GROUP_BYTES:
        raise ValueError('Invalid map container size')
    blocks, seen, container = [], set(), bytearray()
    while len(container) < size:
        if sector in seen or sector <= 0 or (sector + 1) * 520 > dat2['size']:
            raise ValueError('Invalid map sector chain')
        seen.add(sector)
        block = fetch(dat2, sector * 520, sector * 520 + 519)
        if (len(block) != 520 or struct.unpack('>HH', block[:4]) != (group, len(blocks))
                or block[7] != index):
            raise ValueError(f'Invalid sector header for index {index} group {group}')
        blocks.append((sector, block))
        container.extend(block[8:8 + min(512, size - len(container))])
        sector = int.from_bytes(block[4:7], 'big')
        if len(container) == size and sector != 0:
            raise ValueError('Map sector chain continues beyond declared container size')
    return bytes(container), blocks


def container_payload(container):
    if len(container) < 5 or container[0] not in (0, 1, 2):
        raise ValueError('Invalid map container header')
    size = int.from_bytes(container[1:5], 'big')
    end = (5 if container[0] == 0 else 9) + size
    if size > MAX_GROUP_BYTES or len(container) not in (end, end + 2):
        raise ValueError('Incorrect map container length')
    return container[:end], container[end:]


def decode_reference(container):
    payload, _ = container_payload(container)
    kind = payload[0]
    if kind == 0:
        return payload[5:]
    length = int.from_bytes(payload[5:9], 'big')
    if length > MAX_GROUP_BYTES:
        raise ValueError('Oversized map reference table')
    if kind == 1:
        decoder = bz2.BZ2Decompressor()
        raw = decoder.decompress(b'BZh1' + payload[9:], max_length=length + 1)
    else:
        decoder = zlib.decompressobj(16 + zlib.MAX_WBITS)
        raw = decoder.decompress(payload[9:], length + 1)
    if len(raw) != length or not decoder.eof or decoder.unused_data:
        raise ValueError('Incorrect map reference decompression length')
    return raw


def validate_map(container, entry):
    # Bytes after offset 5 may be encrypted. The Rust loader alone uses keys.
    payload, trailer = container_payload(container)
    if zlib.crc32(payload) != entry['crc32']:
        raise ValueError(f'Incorrect map CRC for {entry["name"]}')
    if trailer and int.from_bytes(trailer, 'big') != entry['revision'] & 0xffff:
        raise ValueError(f'Incorrect map revision for {entry["name"]}')


def write_blocks(path, blocks):
    with path.open('r+b') as sparse:
        for sector, block in blocks:
            sparse.seek(sector * 520)
            sparse.write(block)


def fetch_maps(output, regions, checkout=None):
    regions = list(dict.fromkeys(regions))
    if not regions:
        raise ValueError('No regions selected')
    output.mkdir(parents=True, exist_ok=True)
    allowed = {*FILES, 'selected-maps-manifest.json'}
    if any(p.name not in allowed or not p.is_file() or p.is_symlink()
           for p in output.iterdir()):
        raise ValueError('Output must be empty or contain only this maps-only tool output')
    pointers = {name: pointer(name, checkout) for name in FILES}
    objects = lfs_objects(pointers)
    indexes = {}
    for name in FILES[1:]:
        obj = objects[pointers[name]['oid']]
        if obj['size'] > 6 * 65536:
            raise ValueError('Oversized cache index')
        data = FETCH.read_range(obj, 0, obj['size'] - 1)
        if len(data) % 6 or hashlib.sha256(data).hexdigest() != obj['oid']:
            raise ValueError(f'Incorrect pinned index hash/length for {name}')
        indexes[name] = data
    dat2 = objects[pointers[FILES[0]]['oid']]
    ref_container, ref_blocks = read_group(
        dat2, 255, 5, index_entry(indexes[FILES[2]], 5), FETCH.read_range)
    table = reference_table(decode_reference(ref_container))
    selected = map_selection(table, regions)
    manifest_path = output / 'selected-maps-manifest.json'
    manifest_path.unlink(missing_ok=True)
    sparse_path = output / FILES[0]
    with sparse_path.open('wb'):
        pass
    # Sparse indexes expose ONLY selected entries to the established loader.
    for name, groups in ((FILES[2], [5]), (FILES[1], [e['group'] for e in selected])):
        data = bytearray((max(groups) + 1) * 6)
        for group in groups:
            data[group * 6:group * 6 + 6] = indexes[name][group * 6:group * 6 + 6]
        (output / name).write_bytes(data)
    write_blocks(sparse_path, ref_blocks)
    records = [{'index': 255, 'group': 5, 'sectors': [s for s, _ in ref_blocks],
                'container_bytes': len(ref_container),
                'container_sha256': hashlib.sha256(ref_container).hexdigest()}]
    for entry in selected:
        container, blocks = read_group(
            dat2, 5, entry['group'], index_entry(indexes[FILES[1]], entry['group']),
            FETCH.read_range)
        validate_map(container, entry)
        write_blocks(sparse_path, blocks)
        records.append({**entry, 'sectors': [s for s, _ in blocks],
                        'container_bytes': len(container),
                        'container_sha256': hashlib.sha256(container).hexdigest()})
        print(f'Validated {entry["name"]}, group {entry["group"]}, '
              f'{len(blocks)} sectors, {len(container)} container bytes', flush=True)
    manifest = {
        'revision': REVISION, 'cache_revision': 530,
        'pointer_source': 'trusted-local-git' if checkout is not None else API,
        'pointers': pointers, 'regions': [list(r) for r in regions],
        'reference_table': {k: v for k, v in table.items() if k != 'groups'},
        'groups': records, 'allowed_indexes': [5, 255],
        'downloaded_index_bytes': sum(map(len, indexes.values())),
        'downloaded_sector_bytes': sum(len(r['sectors']) for r in records) * 520,
        'output_sha256': {name: hashlib.sha256((output / name).read_bytes()).hexdigest()
                          for name in FILES[1:]},
        'limitations': ['Partial maps only; no full-cache or dat2 SHA-256 verification.',
                        'Map CRCs/revisions checked against fetched table 255:5.',
                        'No map decryption here; Rust DiskCache uses configured keys.',
                        'No object definitions/models; collision footprints are incomplete.',
                        'No client playthrough or full geometry acceptance.']}
    manifest_path.write_text(json.dumps(manifest, indent=2) + '\n')
    print(f'Total selected dat2 bytes: {manifest["downloaded_sector_bytes"]}', flush=True)
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--regions', type=region, nargs='+', required=True,
                        metavar='RX,RY', help='exact squares; both m and l archives required')
    parser.add_argument('--checkout', type=Path,
                        help='trusted local partial/bare Git repo with pinned pointers; '
                             'otherwise use the pinned GitLab raw-file API')
    args = parser.parse_args()
    fetch_maps(args.output, args.regions, args.checkout)


if __name__ == '__main__':
    main()
