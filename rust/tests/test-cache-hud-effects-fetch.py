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


if __name__ == '__main__':
    unittest.main()
