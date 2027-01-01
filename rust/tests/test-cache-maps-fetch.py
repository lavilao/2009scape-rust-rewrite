#!/usr/bin/env python3
"""Deterministic, synthetic map metadata/sectors only. No network or media."""

import argparse
import bz2
import gzip
import hashlib
import importlib.util
import json
import struct
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location(
    'maps_fetch', Path(__file__).with_name('cache-maps-fetch.py'))
FETCH = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(FETCH)


def number(value, version):
    if version == 7 and value >= 32768:
        return struct.pack('>I', value | 0x80000000)
    return struct.pack('>H', value)


def table_fixture(version=6, flags=1, groups=None):
    if groups is None:
        groups = [(2, 'l54_48', 11, 3), (7, 'm54_48', 22, 4),
                  (40000, 'm50_53', 33, 5), (40002, 'l50_53', 44, 6)]
    data = bytes([version]) + (struct.pack('>I', 530) if version >= 6 else b'')
    data += bytes([flags]) + number(len(groups), version)
    last = 0
    for group, *_ in groups:
        data += number(group - last, version)
        last = group
    if flags & 1:
        data += b''.join(struct.pack('>I', FETCH.name_hash(n)) for _, n, *_ in groups)
    data += b''.join(struct.pack('>I', c) for _, _, c, _ in groups)
    if flags & 2:
        data += bytes(64 * len(groups))
    data += b''.join(struct.pack('>I', r) for _, _, _, r in groups)
    data += number(1, version) * len(groups)  # one sub-file each
    data += number(0, version) * len(groups)  # sub-file ID zero
    if flags & 1:
        data += bytes(4 * len(groups))
    return data


def container(raw, kind=0, revision=None):
    if kind == 0:
        data = bytes([kind]) + struct.pack('>I', len(raw)) + raw
    else:
        packed = bz2.compress(raw, compresslevel=1)[4:] if kind == 1 else gzip.compress(raw, mtime=0)
        data = bytes([kind]) + struct.pack('>II', len(packed), len(raw)) + packed
    return data + (b'' if revision is None else struct.pack('>H', revision))


def block(group=7, chunk=0, next_sector=0, index=5, payload=b''):
    return (struct.pack('>HH', group, chunk) + next_sector.to_bytes(3, 'big')
            + bytes([index]) + payload.ljust(512, b'\0'))


class ReferenceTests(unittest.TestCase):
    def test_named_delta_ids_and_large_plain_u16_v5_v6_and_smart_v7(self):
        for version in (5, 6, 7):
            for flags in (1, 3):
                with self.subTest(version=version, flags=flags):
                    table = FETCH.reference_table(table_fixture(version, flags))
                    self.assertEqual([e['group'] for e in table['groups']], [2, 7, 40000, 40002])
                    self.assertEqual(table['revision'], 530 if version >= 6 else None)
                    selected = FETCH.map_selection(table, [(54, 48), (50, 53), (54, 48)])
                    self.assertEqual([e['name'] for e in selected],
                                     ['m54_48', 'l54_48', 'm50_53', 'l50_53'])
                    self.assertEqual([e['group'] for e in selected], [7, 2, 40000, 40002])
                    self.assertEqual({e['index'] for e in selected}, {5})

    def test_hash_vectors_match_established_loader(self):
        self.assertEqual(FETCH.name_hash('m50_50'), -1123920270 & 0xffffffff)
        self.assertEqual(FETCH.name_hash('l50_50'), -1152549421 & 0xffffffff)

    def test_all_truncations_and_trailing_bytes_rejected(self):
        data = table_fixture()
        for length in range(len(data)):
            with self.subTest(length=length), self.assertRaises(ValueError):
                FETCH.reference_table(data[:length])
        with self.assertRaisesRegex(ValueError, 'Trailing'):
            FETCH.reference_table(data + b'\0')

    def test_unsupported_unnamed_and_duplicate_ids_rejected(self):
        for data in (b'\x04', table_fixture(flags=0), table_fixture(flags=5),
                     table_fixture(groups=[(1, 'm1_1', 1, 1), (1, 'l1_1', 2, 2)])):
            with self.subTest(data=data), self.assertRaises(ValueError):
                FETCH.reference_table(data)

    def test_missing_ambiguous_multifile_empty_and_invalid_regions_rejected(self):
        table = FETCH.reference_table(table_fixture())
        for regions in ([], [(55, 48)], [(-1, 48)], [(54, 256)]):
            with self.subTest(regions=regions), self.assertRaises(ValueError):
                FETCH.map_selection(table, regions)
        table['groups'].append(dict(table['groups'][0]))
        with self.assertRaisesRegex(ValueError, 'ambiguous'):
            FETCH.map_selection(table, [(54, 48)])
        table['groups'].pop()
        table['groups'][0]['files'] = 2
        with self.assertRaisesRegex(ValueError, 'multi-file'):
            FETCH.map_selection(table, [(54, 48)])

    def test_explicit_region_cli(self):
        self.assertEqual(FETCH.region('54,48'), (54, 48))
        self.assertEqual(FETCH.region('50_53'), (50, 53))
        for value in ('uzer', '54', '54,48,1', '-1,48', '256,48', 'm54_48'):
            with self.subTest(value=value), self.assertRaises(argparse.ArgumentTypeError):
                FETCH.region(value)

    def test_reference_compression_and_crc_revision_without_decryption(self):
        raw = table_fixture()
        for kind in (0, 1, 2):
            data = container(raw, kind, 9)
            self.assertEqual(FETCH.decode_reference(data), raw)
            entry = {'name': 'm54_48', 'crc32': zlib.crc32(data[:-2]), 'revision': 9}
            FETCH.validate_map(data, entry)
            for bad in ({**entry, 'crc32': 0}, {**entry, 'revision': 8}):
                with self.assertRaises(ValueError):
                    FETCH.validate_map(data, bad)
            with self.assertRaises(ValueError):
                FETCH.decode_reference(data[:-3])
        bomb = container(bytes(1024), 2)
        bad_length = bomb[:5] + struct.pack('>I', 1) + bomb[9:]
        with self.assertRaisesRegex(ValueError, 'decompression'):
            FETCH.decode_reference(bad_length)


class Response:
    def __init__(self, status, content_range, data):
        self.status, self.data = status, data
        self.headers = {'Content-Range': content_range}
        self.reads, self.closed = [], False

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.closed = True

    def read(self, limit):
        self.reads.append(limit)
        return self.data[:limit]


class RangeAndSectorTests(unittest.TestCase):
    OBJ = {'size': 10400, 'actions': {'download': {'href': 'https://example.invalid/maps'}}}

    def test_range_rejects_before_reading_any_nonmatching_body(self):
        for status, header in ((200, None), (200, 'bytes 520-1039/10400'),
                               (206, None), (206, 'bytes 0-519/10400'),
                               (206, 'bytes 520-1039/99999')):
            response = Response(status, header, bytes(10400))
            with self.subTest(status=status, header=header):
                with patch.object(FETCH.FETCH.urllib.request, 'urlopen', return_value=response):
                    with self.assertRaisesRegex(ValueError, 'did not honor'):
                        FETCH.FETCH.read_range(self.OBJ, 520, 1039)
                self.assertEqual(response.reads, [])
                self.assertTrue(response.closed)

    def test_exact_range_and_short_long_bodies(self):
        for size in (519, 520, 521):
            response = Response(206, 'bytes 520-1039/10400', bytes(size))
            with patch.object(FETCH.FETCH.urllib.request, 'urlopen', return_value=response) as opened:
                if size == 520:
                    self.assertEqual(FETCH.FETCH.read_range(self.OBJ, 520, 1039), bytes(520))
                else:
                    with self.assertRaisesRegex(ValueError, 'length'):
                        FETCH.FETCH.read_range(self.OBJ, 520, 1039)
            self.assertEqual(opened.call_args.args[0].get_header('Range'), 'bytes=520-1039')
            self.assertEqual(response.reads, [521])
            self.assertTrue(response.closed)

    def test_only_exact_chain_sectors_read(self):
        data = bytes(range(256)) * 3
        calls = []
        sectors = {2: block(payload=data[:512], next_sector=6),
                   6: block(chunk=1, payload=data[512:])}
        def read(obj, first, last):
            calls.append((first, last))
            return sectors[first // 520]
        raw, blocks = FETCH.read_group(self.OBJ, 5, 7, (len(data), 2), read)
        self.assertEqual(raw, data)
        self.assertEqual([s for s, _ in blocks], [2, 6])
        self.assertEqual(calls, [(1040, 1559), (3120, 3639)])

    def test_bad_headers_stop_before_following_pointer(self):
        for bad in (block(group=8, next_sector=6), block(chunk=1, next_sector=6),
                    block(index=6, next_sector=6), bytes(519)):
            calls = []
            def read(*args):
                calls.append(args)
                return bad
            with self.subTest(header=bad[:8]), self.assertRaisesRegex(ValueError, 'header'):
                FETCH.read_group(self.OBJ, 5, 7, (600, 2), read)
            self.assertEqual(len(calls), 1)

    def test_loops_zero_out_of_bounds_and_long_chain_rejected(self):
        for next_sector, size in ((2, 600), (0, 600), (20, 600), (6, 4)):
            calls = []
            def read(*args):
                calls.append(args)
                return block(next_sector=next_sector)
            with self.subTest(next_sector=next_sector), self.assertRaisesRegex(ValueError, 'chain'):
                FETCH.read_group(self.OBJ, 5, 7, (size, 2), read)
            self.assertEqual(len(calls), 1)
        for sector in (0, 20, 19):
            with self.subTest(sector=sector), self.assertRaises(ValueError):
                FETCH.read_group({'size': 10399}, 5, 7, (1, sector), lambda *_: self.fail('GET'))

    def test_forbidden_indexes_rejected_without_network(self):
        for index, group in ((4, 1), (6, 1), (11, 1), (14, 1), (255, 4)):
            with self.subTest(index=index), self.assertRaises(ValueError):
                FETCH.read_group(self.OBJ, index, group, (5, 2), lambda *_: self.fail('GET'))


class PointerAndIntegrationTests(unittest.TestCase):
    def test_pointer_is_strict_and_only_maps_filenames_are_allowed(self):
        text = 'version https://git-lfs.github.com/spec/v1\noid sha256:' + 'a' * 64 + '\nsize 520\n'
        self.assertEqual(FETCH.parse_pointer(text), {'oid': 'a' * 64, 'size': 520})
        for bad in ('whole cache', text + 'more', text.replace('520', '0')):
            with self.assertRaises(ValueError):
                FETCH.parse_pointer(bad)
        for name in ('main_file_cache.idx6', 'main_file_cache.idx4', '../main_file_cache.dat2'):
            with self.assertRaises(ValueError):
                FETCH.pointer(name)
        with patch.object(FETCH.subprocess, 'check_output', return_value=text.encode()) as git:
            FETCH.pointer(FETCH.FILES[0], Path('/trusted/bare.git'))
            self.assertEqual(git.call_args.args[0][-1],
                             f'{FETCH.REVISION}:Server/data/cache/main_file_cache.dat2')
            self.assertEqual(git.call_args.kwargs['env']['GIT_NO_LAZY_FETCH'], '1')

    def test_api_pointer_uses_pinned_project_and_bounded_text_read(self):
        pointer = ('version https://git-lfs.github.com/spec/v1\noid sha256:'
                   + 'b' * 64 + '\nsize 520\n').encode()
        response = Response(200, None, pointer)
        with patch.object(FETCH.urllib.request, 'urlopen', return_value=response) as opened:
            FETCH.pointer(FETCH.FILES[1])
        url = opened.call_args.args[0]
        self.assertIn('projects/2009scape%2F2009scape/', url)
        self.assertIn('Server%2Fdata%2Fcache%2Fmain_file_cache.idx5', url)
        self.assertTrue(url.endswith('/raw?ref=' + FETCH.REVISION))
        self.assertEqual(response.reads, [1025])
        self.assertTrue(response.closed)
        with patch.object(FETCH.urllib.request, 'urlopen',
                          return_value=Response(200, None, bytes(1025))):
            with self.assertRaisesRegex(ValueError, 'non-pointer'):
                FETCH.pointer(FETCH.FILES[0])

    def test_lfs_batch_uses_exact_pointer_objects_and_rejects_extras_or_wrong_size(self):
        pointers = {name: {'oid': str(i) * 64, 'size': 520}
                    for i, name in enumerate(FETCH.FILES)}
        requested = list(pointers.values())
        for batch, succeeds in ((requested, True),
                                (requested + [{'oid': 'f' * 64, 'size': 520}], False),
                                (requested[:-1], False),
                                ([{**p, 'size': 521} for p in requested], False)):
            response = Response(200, None, json.dumps({'objects': batch}).encode())
            with patch.object(FETCH.urllib.request, 'urlopen', return_value=response) as opened:
                if succeeds:
                    self.assertEqual(set(FETCH.lfs_objects(pointers)), {p['oid'] for p in requested})
                else:
                    with self.assertRaises(ValueError):
                        FETCH.lfs_objects(pointers)
            request = json.loads(opened.call_args.args[0].data)
            self.assertEqual(request['objects'], requested)

    def test_complete_fetch_records_exact_regions_and_sparse_indexes(self):
        payloads = [container(b'terrain fixture', revision=3),
                    container(b'loc fixture', revision=4)]
        groups = [(2, 'm54_48', zlib.crc32(payloads[0][:-2]), 3),
                  (7, 'l54_48', zlib.crc32(payloads[1][:-2]), 4),
                  (8, 'm50_53', 0, 1)]
        reference = container(table_fixture(groups=groups), 2)
        dat2 = bytearray(520 * 8)
        for sector, index, group, data in ((1, 255, 5, reference),
                                           (3, 5, 2, payloads[0]), (6, 5, 7, payloads[1])):
            dat2[sector * 520:(sector + 1) * 520] = block(group, index=index, payload=data)
        idx5, idx255 = bytearray(9 * 6), bytearray(6 * 6)
        def entry(data, group, payload, sector):
            data[group * 6:group * 6 + 6] = len(payload).to_bytes(3, 'big') + sector.to_bytes(3, 'big')
        entry(idx255, 5, reference, 1)
        entry(idx5, 2, payloads[0], 3)
        entry(idx5, 7, payloads[1], 6)
        entry(idx5, 8, b'unrelated region never fetched', 7)
        files = dict(zip(FETCH.FILES, (bytes(dat2), bytes(idx5), bytes(idx255))))
        pointers = {name: {'oid': hashlib.sha256(data).hexdigest(), 'size': len(data)}
                    for name, data in files.items()}
        objects = {p['oid']: dict(p) for p in pointers.values()}
        data_by_oid = {pointers[n]['oid']: d for n, d in files.items()}
        ranges = []
        def read(obj, first, last):
            ranges.append((obj['oid'], first, last))
            return data_by_oid[obj['oid']][first:last + 1]
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp)
            with patch.object(FETCH, 'pointer', side_effect=lambda n, _: pointers[n]), \
                    patch.object(FETCH, 'lfs_objects', return_value=objects), \
                    patch.object(FETCH.FETCH, 'read_range', side_effect=read):
                manifest = FETCH.fetch_maps(output, [(54, 48)])
            self.assertEqual(manifest['regions'], [[54, 48]])
            self.assertEqual([(g['index'], g['group']) for g in manifest['groups']],
                             [(255, 5), (5, 2), (5, 7)])
            dat_oid = pointers[FETCH.FILES[0]]['oid']
            self.assertEqual([(a, b) for oid, a, b in ranges if oid == dat_oid],
                             [(520, 1039), (1560, 2079), (3120, 3639)])
            self.assertEqual(manifest['downloaded_sector_bytes'], 1560)
            self.assertEqual(json.loads((output / 'selected-maps-manifest.json').read_text()), manifest)
            self.assertEqual((output / FETCH.FILES[1]).stat().st_size, 8 * 6)
            self.assertEqual((output / FETCH.FILES[1]).read_bytes()[:12], bytes(12))
            self.assertEqual((output / FETCH.FILES[0]).read_bytes()[1040:1560], bytes(520))
            (output / 'unrelated-file').touch()
            with self.assertRaisesRegex(ValueError, 'Output'):
                FETCH.fetch_maps(output, [(54, 48)])


if __name__ == '__main__':
    unittest.main()
