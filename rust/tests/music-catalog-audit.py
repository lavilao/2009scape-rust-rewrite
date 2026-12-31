#!/usr/bin/env python3
"""Compare the music catalog with an existing local reference Git repository.

Run with python3 rust/tests/music-catalog-audit.py /path/to/reference/repository
Reads pinned text metadata and optional extracted enum metadata. No music assets
are read. The enum extractor is restricted to index 17 and its reference table.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

REVISION = "88f3482b0f86f9d8e22bab6172950c664d512d33"
SOURCE_PATH = "dumps/530/music_location_unlocks.txt"
SOURCE_SHA256 = "9c4548d8c46e82d869993c719dfb42dccdd963bdc9d8a1fdc4729c5382efd23a"
ENUM_GROUP_SHA256 = "fde023812b0339757e77bb15d724594bc2b4cd93dc90353e8b6f3ad6e9528b34"
# Index-17 enums 1345, 1349 and 1351 supply three named rows missing from
# the loose text dump. All remaining named rows agree with that dump.
CACHE_ADDITIONS = [
    (592, 636, "Winter Funfare", "during Myths of the White Lands."),
    (
        593,
        634,
        "The Dance of the Snow Queen",
        "during or after the Christmas 2008 holiday event.",
    ),
    (595, 635, "Cavernous Mythology", "during Myths of the White Lands."),
]


def audit(repository, catalog, enum_metadata=None):
    source = subprocess.check_output(
        ["git", "-C", str(repository), "show", f"{REVISION}:{SOURCE_PATH}"]
    )
    assert hashlib.sha256(source).hexdigest() == SOURCE_SHA256, "Reference hash changed"
    rows = source.decode("utf-8").splitlines()
    assert len(rows) == 633, "Reference row count changed"
    by_archive = {}
    named_rows = 0
    for row in rows:
        list_index = int(row.split("arrayId=", 1)[1].split(",", 1)[0])
        archive = int(row.split("fileId=", 1)[1].split(",", 1)[0])
        name = row.split(", name=", 1)[1].split(", unlock=", 1)[0]
        hint = row.split(", unlock=", 1)[1].removesuffix("]")
        if name.strip():
            named_rows += 1
            by_archive.setdefault(archive, (archive, list_index, name, hint))
    assert named_rows == 580
    assert len(by_archive) == 573
    for entry in CACHE_ADDITIONS:
        assert entry[0] not in by_archive
        by_archive[entry[0]] = entry
    if enum_metadata is not None:
        raw = (enum_metadata / "index-17-group-5.bin").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == ENUM_GROUP_SHA256
        manifest = json.loads((enum_metadata / "metadata-manifest.json").read_text())
        assert manifest["revision"] == REVISION
        from_cache = {
            entry["id"]: (
                entry["id"],
                entry["list_index"],
                entry["name"],
                entry["unlock_hint"],
            )
            for entry in manifest["all_catalog"]
        }
        assert from_cache == by_archive, "Extracted enums differ from catalog sources"

    string = r'"(?:[^"\\]|\\.)*"'
    row_pattern = re.compile(
        rf"^\s*\(([0-9]+), ([0-9]+), ({string}), ({string})\),$", re.MULTILINE
    )
    actual = [
        (int(archive), int(index), json.loads(name), json.loads(hint))
        for archive, index, name, hint in row_pattern.findall(catalog.read_text())
    ]
    expected = [by_archive[archive] for archive in sorted(by_archive)]
    assert actual == expected, "Catalog differs from the pinned reference metadata"
    return {
        "source_sha256": SOURCE_SHA256,
        "reference_rows": len(rows),
        "named_rows": named_rows,
        "source_unique_named_archives": len(expected) - len(CACHE_ADDITIONS),
        "cache_only_named_archives": len(CACHE_ADDITIONS),
        "unique_named_archives": len(expected),
        "duplicate_named_rows": named_rows - len(expected) + len(CACHE_ADDITIONS),
        "blank_rows": len(rows) - named_rows,
        "enum_group_sha256": ENUM_GROUP_SHA256,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "repository", type=Path, help="Existing local reference Git repository"
    )
    parser.add_argument(
        "--enum-metadata",
        type=Path,
        help="Directory produced by music-enum-metadata.py for the pinned cache",
    )
    parser.add_argument(
        "--catalog",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "crates/rs2009-protocol/src/music_tracks/catalog.rs",
    )
    args = parser.parse_args()
    print(
        json.dumps(audit(args.repository, args.catalog, args.enum_metadata), indent=2)
    )


if __name__ == "__main__":
    main()
