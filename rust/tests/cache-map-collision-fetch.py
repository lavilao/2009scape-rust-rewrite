#!/usr/bin/env python3
"""Extend an existing maps-only selection with ONLY its scenery definition groups.

First export actual decoded IDs with selected_maps_export_loc_ids (Rust test).
No key loading, model/sound archives, arbitrary ranges, or full dat2 reads here.
The source is preserved; the output must be a new or empty directory.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    'maps_fetch', Path(__file__).with_name('cache-maps-fetch.py'))
MAPS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MAPS)
DAT = 'main_file_cache.dat2'
IDX16 = 'main_file_cache.idx16'
IDX255 = 'main_file_cache.idx255'
FILES = (DAT, IDX16, IDX255)
MANIFEST = 'selected-map-collision-manifest.json'


def digest(data):
    return hashlib.sha256(data).hexdigest()


def collision_selection(table, loc_ids):
    if (not loc_ids or any(type(i) is not int or not 0 <= i <= 65535 for i in loc_ids)
            or loc_ids != sorted(set(loc_ids))):
        raise ValueError('Decoded scenery IDs must be nonempty, sorted, unique u16 values')
    by_group = {e['group']: e for e in table['groups']}
    selected = []
    for group in sorted({i >> 8 for i in loc_ids}):
        entry = by_group.get(group)
        needed = {i & 255 for i in loc_ids if i >> 8 == group}
        if entry is None or not needed.issubset(entry['sub_ids']):
            raise ValueError(f'Missing scenery definitions in group {group}')
        selected.append({**entry, 'index': 16, 'name': f'loc-definitions-{group}',
                         'selected_sub_ids': sorted(needed)})
    return selected


def read_index(obj):
    if not 0 < obj['size'] <= 6 * 65536:
        raise ValueError('Oversized or empty cache index')
    data = MAPS.FETCH.read_range(obj, 0, obj['size'] - 1)
    if len(data) % 6 or digest(data) != obj['oid']:
        raise ValueError('Incorrect pinned index hash/length')
    return data


def source_blocks(source, manifest):
    """Read only manifest-listed, validated 520-byte sectors; never copy dat2."""
    if (manifest['revision'] != MAPS.REVISION or manifest['cache_revision'] != 530
            or manifest['allowed_indexes'] != [5, 255]):
        raise ValueError('Expected pinned maps-only manifest')
    for name in MAPS.FILES:
        path = source / name
        if path.is_symlink() or not path.is_file():
            raise ValueError('Source cache files must be regular files, not symlinks')
    indexes = {}
    for name in MAPS.FILES[1:]:
        if (source / name).stat().st_size > 6 * 65536:
            raise ValueError('Oversized source index')
        indexes[name] = (source / name).read_bytes()
        if digest(indexes[name]) != manifest['output_sha256'][name]:
            raise ValueError('Source sparse index hash differs from manifest')
    records = manifest['groups']
    allowed = {(r['index'], r['group']) for r in records}
    if len(allowed) != len(records) or (255, 5) not in allowed:
        raise ValueError('Invalid source group selection')
    for name, data in indexes.items():
        if not data or len(data) % 6:
            raise ValueError('Source sparse index must contain complete six-byte entries')
        index = int(name.removeprefix('main_file_cache.idx'))
        populated = {(index, group) for group in range(len(data) // 6)
                     if data[group * 6:group * 6 + 6] != bytes(6)}
        expected = {pair for pair in allowed if pair[0] == index}
        if populated != expected:
            raise ValueError('Source sparse index differs from exact selected group whitelist')
    sectors = [s for r in records for s in r['sectors']]
    if len(set(sectors)) != len(sectors):
        raise ValueError('Overlapping source sectors')
    permitted_sectors = set(sectors)
    blocks, containers = [], {}
    with (source / DAT).open('rb') as stream:
        def read(_obj, first, last):
            if first % 520 or last != first + 519 or first // 520 not in permitted_sectors:
                raise ValueError('Source read outside exact selected sectors')
            stream.seek(first)
            return stream.read(520)
        for record in records:
            index, group = record['index'], record['group']
            name = f'main_file_cache.idx{index}'
            if name not in indexes:
                raise ValueError('Unsupported source index')
            raw, chain = MAPS.read_group(
                manifest['pointers'][DAT], index, group,
                MAPS.index_entry(indexes[name], group), read, allowed=allowed)
            if ([s for s, _ in chain] != record['sectors']
                    or len(raw) != record['container_bytes']
                    or digest(raw) != record['container_sha256']):
                raise ValueError('Source sector/container provenance differs from manifest')
            containers[index, group] = raw
            blocks.extend(chain)
    table = MAPS.reference_table(MAPS.decode_reference(containers[255, 5]))
    selected = MAPS.map_selection(table, [tuple(r) for r in manifest['regions']])
    if allowed != {(255, 5), *((5, e['group']) for e in selected)}:
        raise ValueError('Source contains groups outside exact map selection')
    for entry in selected:
        record = next(r for r in records if (r['index'], r['group']) == (5, entry['group']))
        if any(record[k] != v for k, v in entry.items()):
            raise ValueError('Source map record differs from reference table')
        MAPS.validate_map(containers[5, entry['group']], entry)
    return indexes, blocks


def fetch_collision(source, selection_path, output, checkout=None):
    if (source.resolve() == output.resolve() or source.resolve() in output.resolve().parents
            or output.is_symlink()):
        raise ValueError('Output must be separate from maps-only source')
    if output.exists() and (not output.is_dir() or any(output.iterdir())):
        raise ValueError('Output must be a new or empty directory')
    source_raw = (source / 'selected-maps-manifest.json').read_bytes()
    manifest = json.loads(source_raw)
    selection_raw = selection_path.read_bytes()
    selection = json.loads(selection_raw)
    if selection['source_manifest'] != manifest:
        raise ValueError('Decoded scenery selection belongs to a different source manifest')
    loc_ids = selection['loc_ids']
    if (not loc_ids or any(type(i) is not int or not 0 <= i <= 65535 for i in loc_ids)
            or loc_ids != sorted(set(loc_ids))):
        raise ValueError('Invalid decoded scenery IDs')
    indexes, old_blocks = source_blocks(source, manifest)
    pointers = {n: MAPS.pointer(n, checkout, allowed_files=FILES) for n in FILES}
    for name in (DAT, IDX255):
        if pointers[name] != manifest['pointers'][name]:
            raise ValueError('Source pointer identity differs from pinned upstream')
    objects = MAPS.lfs_objects(pointers)
    idx16 = read_index(objects[pointers[IDX16]['oid']])
    idx255 = read_index(objects[pointers[IDX255]['oid']])
    if idx255[30:36] != indexes[IDX255][30:36]:
        raise ValueError('Source map reference entry differs from pinned index')
    dat2 = objects[pointers[DAT]['oid']]
    raw, blocks = MAPS.read_group(dat2, 255, 16, MAPS.index_entry(idx255, 16),
                                  MAPS.FETCH.read_range, allowed={(255, 16)})
    table = MAPS.reference_table(MAPS.decode_reference(raw), require_names=False,
                                 include_sub_ids=True)
    selected = collision_selection(table, loc_ids)
    allowed = {(16, e['group']) for e in selected}
    records = [{'index': 255, 'group': 16, 'sectors': [s for s, _ in blocks],
                'container_bytes': len(raw), 'container_sha256': digest(raw)}]
    new_blocks = list(blocks)
    for entry in selected:
        raw, chain = MAPS.read_group(dat2, 16, entry['group'],
                                     MAPS.index_entry(idx16, entry['group']),
                                     MAPS.FETCH.read_range, allowed=allowed)
        MAPS.validate_map(raw, entry)
        if len(MAPS.container_payload(raw)[1]) != 2:
            raise ValueError('Scenery definition revision trailer is required')
        new_blocks.extend(chain)
        records.append({**entry, 'sectors': [s for s, _ in chain],
                        'container_bytes': len(raw), 'container_sha256': digest(raw)})
        print(f'Validated loc group {entry["group"]}: {len(chain)} sectors, '
              f'{len(entry["selected_sub_ids"])} selected definitions', flush=True)
    sectors = [s for s, _ in old_blocks + new_blocks]
    if len(set(sectors)) != len(sectors):
        raise ValueError('Overlapping map/definition sector chains')
    output.mkdir(parents=True, exist_ok=True)
    with (output / DAT).open('xb') as stream:
        for sector, block in old_blocks + new_blocks:
            stream.seek(sector * 520)
            stream.write(block)
    sparse16 = bytearray((max(e['group'] for e in selected) + 1) * 6)
    for entry in selected:
        group = entry['group']
        sparse16[group * 6:group * 6 + 6] = idx16[group * 6:group * 6 + 6]
    sparse255 = bytearray(17 * 6)
    for group in (5, 16):
        sparse255[group * 6:group * 6 + 6] = idx255[group * 6:group * 6 + 6]
    output_indexes = {'main_file_cache.idx5': indexes['main_file_cache.idx5'],
                      IDX16: sparse16, IDX255: sparse255}
    for name, data in output_indexes.items():
        with (output / name).open('xb') as stream:
            stream.write(data)
    with (output / 'selected-maps-manifest.json').open('xb') as stream:
        stream.write(source_raw)
    result = {'revision': MAPS.REVISION, 'cache_revision': 530,
              'allowed_indexes': [5, 16, 255], 'regions': manifest['regions'],
              'source_manifest_sha256': digest(source_raw),
              'selection_sha256': digest(selection_raw),
              'pointer_source': 'trusted-local-git' if checkout else MAPS.API,
              'pointers': pointers, 'loc_ids': loc_ids,
              'reference_table': {k: v for k, v in table.items() if k != 'groups'},
              'groups': records,
              'downloaded_index_bytes': len(idx16) + len(idx255),
              'downloaded_sector_bytes': len(new_blocks) * 520,
              'preserved_map_sector_bytes': len(old_blocks) * 520,
              'combined_sector_bytes': len(sectors) * 520,
              'output_sha256': {n: digest(d) for n, d in output_indexes.items()},
              'limitations': ['Base scenery collision definitions only; no transform state.',
                              'No models, graphics, sound archives or client playthrough.',
                              'Unselected squares blocked; no full geometry/gameplay parity.',
                              'Partial dat2; full source SHA-256 cannot be verified.']}
    with (output / MANIFEST).open('x') as stream:
        stream.write(json.dumps(result, indent=2) + '\n')
    print(f'Added {len(new_blocks) * 520} dat2 bytes; '
          f'{len(idx16) + len(idx255)} pinned index bytes', flush=True)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='completed maps-only cache')
    parser.add_argument('selection', type=Path, help='Rust decoded scenery ID export')
    parser.add_argument('output', type=Path, help='new/empty combined cache directory')
    parser.add_argument('--checkout', type=Path, help='trusted pinned-pointer Git checkout')
    args = parser.parse_args()
    fetch_collision(args.source, args.selection, args.output, args.checkout)


if __name__ == '__main__':
    main()
