#!/usr/bin/env python3
"""Source audit regression checks; no network/cache/compilation required."""
import importlib.util
from pathlib import Path
import tempfile
import sys
sys.dont_write_bytecode = True
import unittest

spec = importlib.util.spec_from_file_location('audit', Path(__file__).with_name('npc-audio-audit.py'))
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
TARGET = Path(__file__).resolve().parents[1]/'crates/rs2009-protocol/src/npc_combat_data.json'

class AuditTests(unittest.TestCase):
    def test_source_hash_mismatch_is_rejected(self):
        with self.assertRaisesRegex(ValueError, 'SHA256'):
            audit.extract(b'[]')

    def test_catalog_is_canonical_and_complete(self):
        rows = audit.json.loads(TARGET.read_text())
        self.assertEqual(TARGET.read_text(), audit.encoded(rows))
        self.assertEqual(len(rows), 8033)
        self.assertEqual(len({r[0] for r in rows}),8033)
        self.assertEqual(rows, sorted(rows))
        self.assertEqual(sum(r[1] is not None for r in rows),1545)
        self.assertEqual(sum(r[1] == [0,0,0] for r in rows),9)
        self.assertEqual(len({v for r in rows if r[1] for v in r[1] if v}),322)

    def test_mutated_or_truncated_extraction_fails(self):
        # Use the bundled extraction to exercise exact-output verification.
        expected = TARGET.read_text()
        original = audit.read_source, audit.extract
        try:
            audit.read_source = lambda _: b''
            audit.extract = lambda _: audit.json.loads(expected)
            with tempfile.TemporaryDirectory() as directory:
                target = Path(directory)/'metadata.json'
                target.write_text(expected.replace('511,513,512','511,512,513',1))
                with self.assertRaisesRegex(ValueError,'differs'):
                    audit.audit(Path(directory),target)
                target.write_text(audit.encoded(audit.json.loads(expected)[:-1]))
                with self.assertRaisesRegex(ValueError,'differs'):
                    audit.audit(Path(directory),target)
        finally:
            audit.read_source,audit.extract = original

if __name__ == '__main__':
    unittest.main()
