#!/usr/bin/env python3
"""Offline checks for the selected-sector reference downloader."""

import importlib.util
import unittest
from pathlib import Path
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location(
    'cache_fetch', Path(__file__).with_name('cache-hud-effects-fetch.py'))
FETCH = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(FETCH)


class SelectionTests(unittest.TestCase):
    def test_chat_selection_starts_with_only_the_miscellaneous_reference(self):
        self.assertEqual(FETCH.selection(chat=True), ([10, 255], [(255, 10)]))
        for args in ({'npc_ids': [1]}, {'bas': True}, {'sprite_groups': [494]},
                     {'effect_groups': [511]}, {'sequence_ids': [422]}):
            with self.subTest(args=args), self.assertRaises(ValueError):
                FETCH.selection(chat=True, **args)

    def test_chat_dictionary_is_resolved_by_name_and_single_file(self):
        table = {'groups': [{'group': 1, 'name_hash': 123, 'files': 1},
                            {'group': 7, 'name_hash': 456, 'files': 1}]}
        self.assertEqual(FETCH.chat_group_from_table(table, 456), 7)
        for groups in ([], [{'group': 1, 'name_hash': 456, 'files': 2}],
                       [{'group': 1, 'name_hash': 456, 'files': 1},
                        {'group': 7, 'name_hash': 456, 'files': 1}]):
            with self.subTest(groups=groups), self.assertRaises(ValueError):
                FETCH.chat_group_from_table({'groups': groups}, 456)

    def test_targeted_npcs_fetch_only_definitions_and_their_reference_table(self):
        self.assertEqual(FETCH.selection(npc_ids=[1, 9, 613, 1880, 8368, 1]),
                         ([18, 255], [(255, 18), (18, 0), (18, 4), (18, 14), (18, 65)]))
        self.assertEqual(FETCH.selection(npc_ids=[0, 65535]),
                         ([18, 255], [(255, 18), (18, 0), (18, 511)]))

    def test_invalid_or_mixed_npc_metadata_selection_is_rejected(self):
        for ids in ([], [-1], [65536]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                FETCH.selection(npc_ids=ids)
        for other in ({'sprite_groups': [494]}, {'effect_groups': [511]},
                      {'sequence_ids': [8754]}):
            with self.subTest(other=other), self.assertRaises(ValueError):
                FETCH.selection(npc_ids=[1], **other)

    def test_targeted_sequences_fetch_metadata_and_no_audio_indexes(self):
        self.assertEqual(FETCH.selection(sequence_ids=[8754, 8756, 422]),
                         ([20, 255], [(255, 20), (20, 68), (20, 3)]))
        for ids in ([], [-1], [65536]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                FETCH.selection(sequence_ids=ids)
        with self.assertRaises(ValueError):
            FETCH.selection(effect_groups=[511], sequence_ids=[8754])

    def test_targeted_effects_exclude_sprites_fonts_and_music_indexes(self):
        indexes, selected = FETCH.selection(effect_groups=[511, 513, 512, 4527, 511])
        self.assertEqual(indexes, [4, 255])
        self.assertEqual(selected, [(255, 4), (4, 511), (4, 513), (4, 512), (4, 4527)])

    def test_invalid_or_mixed_effect_selection_is_rejected(self):
        for groups in ([], [-1], [65536]):
            with self.subTest(groups=groups), self.assertRaises(ValueError):
                FETCH.selection(effect_groups=groups)
        with self.assertRaises(ValueError):
            FETCH.selection([494], [511])

    def test_targeted_sprites_exclude_effects_fonts_and_music_indexes(self):
        indexes, selected = FETCH.selection([1020, 1021, 1022, 1023, 1025, 1020])
        self.assertEqual(indexes, [8, 255])
        self.assertEqual(selected, [(255, 8), (8, 1020), (8, 1021),
                                    (8, 1022), (8, 1023), (8, 1025)])

    def test_default_selection_contains_every_footer_state_and_no_music(self):
        indexes, selected = FETCH.selection()
        self.assertEqual(indexes, [3, 4, 8, 13, 255])
        self.assertIn((3, 548), selected)
        self.assertIn((8, 907), selected)
        self.assertTrue(set((8, group) for group in range(1017, 1026)) <= set(selected))
        self.assertTrue(all(index not in (6, 11) for index, _ in selected))

    def test_invalid_sprite_groups_are_rejected(self):
        for groups in ([], [-1], [65536]):
            with self.subTest(groups=groups), self.assertRaises(ValueError):
                FETCH.selection(groups)


class ItemSelectionTests(unittest.TestCase):
    def test_item_selection_fetches_only_metadata_and_its_reference(self):
        self.assertEqual(FETCH.selection(item_ids=[526, 1277, 199, 526]),
                         ([19, 255], [(255, 19), (19, 2), (19, 4), (19, 0)]))
        self.assertEqual(FETCH.selection(item_ids=[0, 65535]),
                         ([19, 255], [(255, 19), (19, 0), (19, 255)]))

    def test_item_selection_rejects_invalid_and_mixed_requests(self):
        for ids in ([], [-1], [65536]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                FETCH.selection(item_ids=ids)
        for other in ({'npc_ids': [1]}, {'bas': True}, {'chat': True},
                      {'sprite_groups': [494]}, {'effect_groups': [511]}, {'sequence_ids': [422]}):
            with self.subTest(other=other), self.assertRaises(ValueError):
                FETCH.selection(item_ids=[526], **other)


class Response:
    def __init__(self, status, content_range, data):
        self.status = status
        self.headers = {'Content-Range': content_range}
        self.data = data
        self.read_calls = []
        self.closed = False

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.closed = True

    def read(self, limit):
        self.read_calls.append(limit)
        return self.data[:limit]


class RangeTests(unittest.TestCase):
    def read(self, response):
        obj = {'size': 10400, 'actions': {'download': {
            'href': 'https://example.invalid/authorized-cache'}}}
        with patch.object(FETCH.urllib.request, 'urlopen', return_value=response) as open_url:
            result = FETCH.read_range(obj, 520, 1039)
        self.assertEqual(open_url.call_args.args[0].headers['Range'], 'bytes=520-1039')
        return result

    def test_reads_only_the_requested_sector(self):
        response = Response(206, 'bytes 520-1039/10400', bytes(520))
        self.assertEqual(self.read(response), bytes(520))
        self.assertEqual(response.read_calls, [521])
        self.assertTrue(response.closed)

    def test_full_object_response_is_closed_before_reading_body(self):
        response = Response(200, None, bytes(10400))
        with self.assertRaisesRegex(ValueError, 'did not honor'):
            self.read(response)
        self.assertEqual(response.read_calls, [])
        self.assertTrue(response.closed)

    def test_incorrect_range_or_object_size_is_closed_before_reading_body(self):
        for content_range in [None, 'bytes 0-519/10400', 'bytes 520-1039/99999']:
            with self.subTest(content_range=content_range):
                response = Response(206, content_range, bytes(520))
                with self.assertRaisesRegex(ValueError, 'did not honor'):
                    self.read(response)
                self.assertEqual(response.read_calls, [])
                self.assertTrue(response.closed)

    def test_incorrect_sector_length_is_rejected(self):
        for size in [519, 521]:
            with self.subTest(size=size):
                response = Response(206, 'bytes 520-1039/10400', bytes(size))
                with self.assertRaisesRegex(ValueError, 'length'):
                    self.read(response)
                self.assertTrue(response.closed)



class BasSelectionTests(unittest.TestCase):
    def test_bas_selection_is_metadata_only(self):
        self.assertEqual(FETCH.selection(bas=True), ([2, 255], [(255, 2), (2, 32)]))

    def test_bas_selection_is_exclusive(self):
        with self.assertRaises(ValueError):
            FETCH.selection(npc_ids=[1], bas=True)

if __name__ == '__main__':
    unittest.main()
