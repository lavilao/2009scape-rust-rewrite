#!/usr/bin/env python3
"""Device-free checks for the combat spell source-metadata audit."""

import contextlib
import importlib.util
import io
import sys
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

SPEC = importlib.util.spec_from_file_location(
    "spell_audio_audit", Path(__file__).with_name("spell-audio-audit.py")
)
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class SpellAudioAuditTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repository = Path(self.directory.name)
        self.server = self.repository / "rust/crates/rs2009-server/src/world/magic.rs"
        self.catalogue = self.repository / "rust/crates/rs2009-protocol/src/magic.rs"
        self.server.parent.mkdir(parents=True)
        self.catalogue.parent.mkdir(parents=True)
        self.catalogue.write_text(
            'spell!(STANDARD, "Bind", 20, 30.0, 710, Attack(0, Freeze(9)), 561:2),\n'
            'spell!(STANDARD, "Varrock", 25, 35.0, 714, Teleport(3213, 3424), 563:1),\n'
            'spell!(ANCIENT, "Ice Blitz", 82, 46.0, 1978, Attack(26, Freeze(24)), 565:2),\n'
        )
        self.expected = {"Bind": (101, 99), "Ice Blitz": (171, 169)}

    def audit_rows(self, rows):
        self.server.write_text(
            "pub(super) fn combat_audio() {\n" + rows + "\n}\npub(super) fn impact() {}\n"
        )
        with patch.object(AUDIT, "reference_pairs", return_value=self.expected):
            with contextlib.redirect_stdout(io.StringIO()):
                AUDIT.audit(self.repository, self.repository)

    def test_exact_combat_rows_pass_without_utility_rows(self):
        self.audit_rows('"Bind" => (101, 99),\n"Ice Blitz" => (171, 169),')

    def test_missing_combat_spell_fails(self):
        with self.assertRaisesRegex(ValueError, "each shipped combat spell"):
            self.audit_rows('"Bind" => (101, 99),')

    def test_duplicate_combat_spell_fails(self):
        with self.assertRaisesRegex(ValueError, "each shipped combat spell"):
            self.audit_rows(
                '"Bind" => (101, 99),\n"Bind" => (101, 99),\n"Ice Blitz" => (171, 169),'
            )

    def test_changed_impact_sound_fails(self):
        with self.assertRaisesRegex(ValueError, "Original source differs"):
            self.audit_rows('"Bind" => (101, 100),\n"Ice Blitz" => (171, 169),')

    def test_unverified_utility_mapping_fails(self):
        with self.assertRaisesRegex(ValueError, "each shipped combat spell"):
            self.audit_rows(
                '"Bind" => (101, 99),\n"Ice Blitz" => (171, 169),\n"Varrock" => (1, 2),'
            )

    def test_changed_reference_content_fails_before_parsing(self):
        source = self.repository / AUDIT.CLASSES[0]
        source.parent.mkdir(parents=True)
        source.write_bytes(b"unverified reference content")
        with self.assertRaisesRegex(ValueError, "Reference hash changed"):
            AUDIT.reference_pairs(self.repository)


if __name__ == "__main__":
    unittest.main()
