#!/usr/bin/env python3
"""Offline synthetic sectors only: no network, protected media, or key handling."""
import importlib.util
import json
import struct
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


FETCH = load('collision_fetch', 'cache-map-collision-fetch.py')
FIX = load('map_test_fixtures', 'test-cache-maps-fetch.py')
MAPS = FETCH.MAPS


def entry(index, group, payload, sector):
    index[group * 6:group * 6 + 6] = len(payload).to_bytes(3, 'big') + sector.to_bytes(3, 'big')


class SelectionTests(unittest.TestCase):
    def test_unnamed_v5_v6_v7_with_optional_digests_and_exact_sub_ids(self):
        for version in (5, 6, 7):
            for flags in (0, 2):
                raw = FIX.table_fixture(version=version, flags=flags)
                with self.subTest(version=version, flags=flags):
                    table = MAPS.reference_table(raw, require_names=False, include_sub_ids=True)
                    self.assertTrue(all(g['name_hash'] is None for g in table['groups']))
                    self.assertTrue(all(g['sub_ids'] == [0] for g in table['groups']))
                    with self.assertRaises(ValueError):
                        MAPS.reference_table(raw)  # maps default remains named-only
                    for length in range(len(raw)):
                        with self.assertRaises(ValueError):
                            MAPS.reference_table(raw[:length], require_names=False)
                    with self.assertRaisesRegex(ValueError, 'Trailing'):
                        MAPS.reference_table(raw + b'\0', require_names=False)

    def test_unnamed_sparse_subfile_deltas(self):
        raw = (b'\x06' + struct.pack('>I', 530) + b'\0' + struct.pack('>HHIIHHHH',
               1, 2, 123, 9, 3, 1, 6, 248))
        table = MAPS.reference_table(raw, require_names=False, include_sub_ids=True)
        self.assertEqual(table['groups'][0]['sub_ids'], [1, 7, 255])
        self.assertEqual(FETCH.collision_selection(table, [519])[0]['selected_sub_ids'], [7])
        for flags in (4, 5, 255):
            with self.assertRaises(ValueError):
                MAPS.reference_table(raw[:5] + bytes([flags]) + raw[6:], require_names=False)

    def test_only_groups_containing_actual_ids_and_required_subfiles(self):
        table = {'groups': [dict(group=g, sub_ids=[0, 1, 255]) for g in (0, 2, 9)]}
        selected = FETCH.collision_selection(table, [1, 255, 512])
        self.assertEqual([g['group'] for g in selected], [0, 2])
        self.assertEqual([g['selected_sub_ids'] for g in selected], [[1, 255], [0]])
        for ids in ([], [65536], [-1], [True], [1, 1], [512, 1], [2], [256]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                FETCH.collision_selection(table, ids)

    def test_explicit_whitelist_cannot_enable_unsupported_indexes(self):
        for index, group in ((4, 0), (6, 0), (7, 0), (11, 0), (14, 0),
                             (255, 4), (255, 7), (16, 256), (16, 3)):
            whitelist = {(index, group)} if (index, group) != (16, 3) else {(16, 2)}
            with self.subTest(index=index, group=group), self.assertRaises(ValueError):
                MAPS.read_group({'size': 10400}, index, group, (1, 1),
                                lambda *_: self.fail('network'), allowed=whitelist)
        with self.assertRaises(ValueError):
            MAPS.pointer(FETCH.IDX16)  # maps-only default unchanged
        for name in ('main_file_cache.idx7', 'main_file_cache.idx4', '../main_file_cache.idx16'):
            with self.assertRaises(ValueError):
                MAPS.pointer(name, allowed_files=FETCH.FILES)

    def test_definition_bad_header_stops_before_next_sector(self):
        for bad in (FIX.block(2, index=16, next_sector=6),
                    FIX.block(0, chunk=1, index=16, next_sector=6),
                    FIX.block(0, index=7, next_sector=6)):
            calls = []
            def read(*args):
                calls.append(args)
                return bad
            with self.assertRaisesRegex(ValueError, 'header'):
                MAPS.read_group({'size': 10400}, 16, 0, (600, 1), read, allowed={(16, 0)})
            self.assertEqual(len(calls), 1)

    def test_strict_ranges_forward_required_action_headers(self):
        obj = {'size': 10400, 'actions': {'download': {
            'href': 'https://example.invalid/selected', 'header': {'X-Test': 'required'}}}}
        for status, header in ((200, None), (206, None), (206, 'bytes 0-519/10400'),
                               (206, 'bytes 520-1039/99999')):
            response = FIX.Response(status, header, bytes(10400))
            with patch.object(MAPS.FETCH.urllib.request, 'urlopen', return_value=response):
                with self.assertRaises(ValueError):
                    MAPS.FETCH.read_range(obj, 520, 1039)
            self.assertEqual(response.reads, [])
            self.assertTrue(response.closed)
        response = FIX.Response(206, 'bytes 520-1039/10400', bytes(520))
        with patch.object(MAPS.FETCH.urllib.request, 'urlopen', return_value=response) as opened:
            MAPS.FETCH.read_range(obj, 520, 1039)
        self.assertEqual(opened.call_args.args[0].get_header('X-test'), 'required')
        self.assertEqual(response.reads, [521])


class FetchTests(unittest.TestCase):
    def fixture(self, root, missing_trailer=False):
        terrain, locs = FIX.container(b'terrain', revision=3), FIX.container(b'locs', revision=4)
        ref5 = FIX.container(FIX.table_fixture(groups=[
            (2, 'm54_48', zlib.crc32(terrain[:-2]), 3),
            (7, 'l54_48', zlib.crc32(locs[:-2]), 4)]))
        defs = [FIX.container(b'\0', revision=r) for r in (8, 9, 10)]
        if missing_trailer:
            defs[0] = defs[0][:-2]
        ref16 = FIX.container(FIX.table_fixture(flags=0, groups=[
            (g, '', zlib.crc32(MAPS.container_payload(raw)[0]), r) for g, raw, r in zip((0, 2, 3), defs, (8, 9, 10))]))
        idx5, idx16, idx255 = bytearray(48), bytearray(24), bytearray(102)
        entry(idx5, 2, terrain, 3)
        entry(idx5, 7, locs, 6)
        entry(idx255, 5, ref5, 200000)  # 104MB logical, only selected sectors read
        entry(idx255, 16, ref16, 10)
        for group, raw, sector in zip((0, 2, 3), defs, (11, 12, 13)):
            entry(idx16, group, raw, sector)
        sectors = {200000: FIX.block(5, index=255, payload=ref5),
                   3: FIX.block(2, payload=terrain), 6: FIX.block(7, payload=locs),
                   10: FIX.block(16, index=255, payload=ref16)}
        sectors.update({s: FIX.block(g, index=16, payload=d)
                        for s, g, d in zip((11, 12, 13), (0, 2, 3), defs)})
        files = {'main_file_cache.idx5': bytes(idx5), FETCH.IDX16: bytes(idx16),
                 FETCH.IDX255: bytes(idx255)}
        pointers = {n: {'oid': FETCH.digest(d), 'size': len(d)} for n, d in files.items()}
        pointers[FETCH.DAT] = {'oid': 'f' * 64, 'size': 200002 * 520}
        data = {pointers[n]['oid']: d for n, d in files.items()}
        calls = []
        def read(obj, first, last):
            calls.append((obj['oid'], first, last))
            if obj['oid'] == 'f' * 64:
                self.assertEqual(last, first + 519)
                self.assertEqual(first % 520, 0)
                return sectors[first // 520]
            return data[obj['oid']][first:last + 1]
        source, output, selection = root / 'maps', root / 'combined', root / 'ids.json'
        with patch.object(MAPS, 'pointer', side_effect=lambda n, *_: pointers[n]), \
                patch.object(MAPS, 'lfs_objects', side_effect=lambda p: {v['oid']: v for v in p.values()}), \
                patch.object(MAPS.FETCH, 'read_range', side_effect=read):
            manifest = MAPS.fetch_maps(source, [(54, 48)])
        selection.write_text(json.dumps({'source_manifest': manifest, 'loc_ids': [0, 512]}))
        calls.clear()
        return source, output, selection, pointers, calls, read

    def run_fetch(self, case):
        source, output, selection, pointers, calls, read = case
        with patch.object(MAPS, 'pointer', side_effect=lambda n, *_, **__: pointers[n]), \
                patch.object(MAPS, 'lfs_objects', side_effect=lambda p: {v['oid']: v for v in p.values()}), \
                patch.object(MAPS.FETCH, 'read_range', side_effect=read):
            return FETCH.fetch_collision(source, selection, output)

    def test_exact_network_selection_preserves_source_and_sparse_output_without_full_reads(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = self.fixture(Path(tmp))
            source, output, selection, pointers, calls, _ = case
            original_manifest = (source / 'selected-maps-manifest.json').read_bytes()
            original_read, original_open = Path.read_bytes, Path.open
            reads = []
            class Guard:
                def __init__(self, stream): self.stream = stream
                def __enter__(self): return self
                def __exit__(self, *args): self.stream.close()
                def seek(self, offset): return self.stream.seek(offset)
                def read(self, size=-1):
                    if size != 520: raise AssertionError('unbounded/dense dat2 read')
                    reads.append(size)
                    return self.stream.read(size)
            def guarded_open(path, mode='r', *args, **kwargs):
                stream = original_open(path, mode, *args, **kwargs)
                return Guard(stream) if path == source / FETCH.DAT and mode == 'rb' else stream
            def bounded_read(path):
                self.assertNotEqual(path.name, FETCH.DAT, 'dense dat2 read_bytes')
                return original_read(path)
            with patch.object(Path, 'read_bytes', bounded_read), patch.object(Path, 'open', guarded_open):
                result = self.run_fetch(case)
            self.assertEqual(reads, [520, 520, 520])
            self.assertEqual(result['allowed_indexes'], [5, 16, 255])
            self.assertEqual([(r['index'], r['group']) for r in result['groups']],
                             [(255, 16), (16, 0), (16, 2)])
            self.assertEqual([(a // 520, b - a + 1) for oid, a, b in calls if oid == 'f' * 64],
                             [(10, 520), (11, 520), (12, 520)])
            self.assertEqual(result['downloaded_sector_bytes'], 1560)
            self.assertEqual(result['downloaded_index_bytes'], 126)
            self.assertEqual(result['combined_sector_bytes'], 3120)
            self.assertEqual((output / 'selected-maps-manifest.json').read_bytes(), original_manifest)
            self.assertEqual((source / 'selected-maps-manifest.json').read_bytes(), original_manifest)
            self.assertEqual((output / 'main_file_cache.idx5').read_bytes(),
                             (source / 'main_file_cache.idx5').read_bytes())
            self.assertEqual((output / FETCH.IDX16).read_bytes()[6:12], bytes(6))
            self.assertLess((output / FETCH.DAT).stat().st_blocks * 512, 100000)
            self.assertEqual(json.loads((output / FETCH.MANIFEST).read_bytes()), result)
            with (source / FETCH.DAT).open('rb') as before, (output / FETCH.DAT).open('rb') as after:
                for sector in (200000, 3, 6):
                    before.seek(sector * 520)
                    after.seek(sector * 520)
                    self.assertEqual(before.read(520), after.read(520))

    def test_safe_output_rejects_source_nonempty_and_symlinks_before_network(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = self.fixture(Path(tmp))
            source, output, selection, *_ = case
            with patch.object(MAPS, 'pointer', side_effect=AssertionError('network')):
                with self.assertRaisesRegex(ValueError, 'separate'):
                    FETCH.fetch_collision(source, selection, source)
                with self.assertRaisesRegex(ValueError, 'separate'):
                    FETCH.fetch_collision(source, selection, source / 'nested')
                output.mkdir()
                (output / 'unrelated').write_text('preserve')
                with self.assertRaisesRegex(ValueError, 'empty'):
                    FETCH.fetch_collision(source, selection, output)
                link = Path(tmp) / 'link'
                link.symlink_to(output, target_is_directory=True)
                with self.assertRaises(ValueError):
                    FETCH.fetch_collision(source, selection, link)
            self.assertEqual((output / 'unrelated').read_text(), 'preserve')

    def test_wrong_export_and_corrupted_source_fail_before_network(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = self.fixture(Path(tmp))
            source, output, selection, *_ = case
            original = selection.read_text()
            selection.write_text(original.replace('"loc_ids": [0, 512]', '"loc_ids": [true]'))
            with patch.object(MAPS, 'pointer', side_effect=AssertionError('network')):
                with self.assertRaisesRegex(ValueError, 'Invalid decoded'):
                    FETCH.fetch_collision(source, selection, output)
                selection.write_text(original.replace('"cache_revision": 530', '"cache_revision": 531'))
                with self.assertRaisesRegex(ValueError, 'different source'):
                    FETCH.fetch_collision(source, selection, output)
                selection.write_text(original)
                with (source / FETCH.DAT).open('r+b') as stream:
                    stream.seek(3 * 520 + 8)
                    stream.write(b'X')
                with self.assertRaisesRegex(ValueError, 'provenance'):
                    FETCH.fetch_collision(source, selection, output)
            self.assertFalse(output.exists())

    def test_source_indexes_reject_extra_groups_and_partial_entries_before_network(self):
        for name in ('main_file_cache.idx5', FETCH.IDX255):
            for defect in ('extra_group', 'partial_entry'):
                with self.subTest(name=name, defect=defect), tempfile.TemporaryDirectory() as tmp:
                    case = self.fixture(Path(tmp))
                    source, output, selection, *_ = case
                    path = source / name
                    data = bytearray(path.read_bytes())
                    if defect == 'extra_group':
                        entry(data, 1, b'extra', 3)
                    else:
                        data += b'X'
                    path.write_bytes(data)
                    manifest_path = source / 'selected-maps-manifest.json'
                    manifest = json.loads(manifest_path.read_bytes())
                    # Keep the supplied provenance internally consistent to
                    # exercise structural validation beyond a hash mismatch.
                    manifest['output_sha256'][name] = FETCH.digest(data)
                    manifest_path.write_text(json.dumps(manifest))
                    export = json.loads(selection.read_bytes())
                    export['source_manifest'] = manifest
                    selection.write_text(json.dumps(export))
                    with patch.object(MAPS, 'pointer', side_effect=AssertionError('network')):
                        with self.assertRaisesRegex(ValueError, 'Source sparse index'):
                            FETCH.fetch_collision(source, selection, output)
                    self.assertFalse(output.exists())

    def test_absent_definition_revision_trailer_rejected_before_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = self.fixture(Path(tmp), missing_trailer=True)
            with self.assertRaisesRegex(ValueError, 'revision trailer'):
                self.run_fetch(case)
            self.assertFalse(case[1].exists())

    def test_bad_index_identity_and_crc_never_publish_success(self):
        for failure in ('index', 'crc', 'revision'):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as tmp:
                case = list(self.fixture(Path(tmp)))
                source, output, selection, pointers, calls, read = case
                def bad_read(obj, first, last):
                    data = read(obj, first, last)
                    if failure == 'index' and obj['oid'] == pointers[FETCH.IDX16]['oid']:
                        return bytes(len(data))
                    if failure != 'index' and obj['oid'] == 'f' * 64 and first == 11 * 520:
                        data = bytearray(data)
                        data[13 if failure == 'crc' else 15] ^= 1
                        return bytes(data)
                    return data
                case[-1] = bad_read
                with self.assertRaises(ValueError):
                    self.run_fetch(case)
                self.assertFalse((output / FETCH.MANIFEST).exists())


if __name__ == '__main__':
    unittest.main()
