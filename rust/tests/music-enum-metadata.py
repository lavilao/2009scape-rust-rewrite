#!/usr/bin/env python3
"""Read revision-530 enum metadata only. Never access index 6 or 11."""

import argparse
import hashlib
import importlib.util
import json
import struct
import subprocess
import urllib.request
from pathlib import Path


def main():
    spec = importlib.util.spec_from_file_location(
        "fetch", str(Path(__file__).with_name("cache-hud-effects-fetch.py"))
    )
    f = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(f)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--offline",
        action="store_true",
        help="Use previously downloaded metadata sectors only",
    )
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    repo = args.repository
    pointers = {
        name: f.pointer(repo, name)
        for name in [
            "main_file_cache.dat2",
            "main_file_cache.idx17",
            "main_file_cache.idx255",
        ]
    }
    request = urllib.request.Request(
        f.BATCH_URL,
        data=json.dumps(
            {
                "operation": "download",
                "transfers": ["basic"],
                "objects": list(pointers.values()),
            }
        ).encode(),
        headers={
            "Accept": "application/vnd.git-lfs+json",
            "Content-Type": "application/vnd.git-lfs+json",
        },
    )
    if args.offline:
        objects = {obj["oid"]: obj for obj in pointers.values()}

        def unavailable(*_):
            raise FileNotFoundError("Selected metadata is unavailable offline")

        f.read_range = unavailable
    else:
        with urllib.request.urlopen(request, timeout=40) as response:
            objects = {obj["oid"]: obj for obj in json.load(response)["objects"]}
    indexes = {}
    for index in [17, 255]:
        name = f"main_file_cache.idx{index}"
        obj = objects[pointers[name]["oid"]]
        path = out / name
        data = (
            path.read_bytes()
            if path.exists()
            else f.read_range(obj, 0, obj["size"] - 1)
        )
        assert hashlib.sha256(data).hexdigest() == obj["oid"]
        path.write_bytes(data)
        indexes[index] = data
    records = []

    def group(index, group):
        assert (index, group) in [(255, 17), (17, 5)]
        size = int.from_bytes(indexes[index][group * 6 : group * 6 + 3], "big")
        sector = int.from_bytes(indexes[index][group * 6 + 3 : group * 6 + 6], "big")
        assert size and sector
        data = bytearray()
        sectors = []
        obj = objects[pointers["main_file_cache.dat2"]["oid"]]
        while len(data) < size:
            assert sector not in sectors and sector * 520 + 519 < obj["size"]
            sectors.append(sector)
            path = out / f"sector-{sector}.bin"
            block = (
                path.read_bytes()
                if path.exists()
                else f.read_range(obj, sector * 520, sector * 520 + 519)
            )
            assert (
                len(block) == 520
                and struct.unpack(">HH", block[:4]) == (group, len(sectors) - 1)
                and block[7] == index
            )
            path.write_bytes(block)
            data.extend(block[8 : 8 + min(512, size - len(data))])
            sector = int.from_bytes(block[4:7], "big")
        raw = f.decompress(data)
        expected = {
            (
                255,
                17,
            ): "bc9d2f5586557a1443ee1a94d214a48b1e87cc58d2ea150579e39280cf17eedb",
            (17, 5): "fde023812b0339757e77bb15d724594bc2b4cd93dc90353e8b6f3ad6e9528b34",
        }
        assert (
            hashlib.sha256(raw).hexdigest() == expected[index, group]
        ), "Pinned enum group changed"
        (out / f"index-{index}-group-{group}.bin").write_bytes(raw)
        records.append(
            {
                "index": index,
                "group": group,
                "sectors": sectors,
                "container_bytes": size,
                "decoded_bytes": len(raw),
                "sha256": hashlib.sha256(raw).hexdigest(),
            }
        )
        print("Read metadata", index, group, len(raw), flush=True)
        return raw

    class Reader:
        def __init__(self, data):
            self.data = data
            self.pos = 0

        def read(self, n):
            v = self.data[self.pos : self.pos + n]
            assert len(v) == n
            self.pos += n
            return v

        def u8(self):
            return self.read(1)[0]

        def u16(self):
            return int.from_bytes(self.read(2), "big")

        def u32(self):
            return int.from_bytes(self.read(4), "big")

        def i32(self):
            return int.from_bytes(self.read(4), "big", signed=True)

        def text(self):
            end = self.data.index(0, self.pos)
            v = self.read(end - self.pos).decode("cp1252")
            self.read(1)
            return v

        def main(self):
            if self.version < 7:
                return self.u16()
            return self.u32() & 0x7FFFFFFF if self.data[self.pos] & 128 else self.u16()

    def reference(data):
        r = Reader(data)
        r.version = r.u8()
        assert r.version in [5, 6, 7]
        if r.version >= 6:
            r.u32()
        flags = r.u8()
        count = r.main()
        ids = []
        acc = 0
        for _ in range(count):
            acc += r.main()
            ids.append(acc)
        if flags & 1:
            r.read(count * 4)
        r.read(count * 4)
        if flags & 2:
            r.read(count * 64)
        r.read(count * 4)
        counts = [r.main() for _ in ids]
        subids = []
        for count in counts:
            acc = 0
            sub = []
            for _ in range(count):
                acc += r.main()
                sub.append(acc)
            subids.append(sub)
        if flags & 1:
            r.read(sum(counts) * 4)
        assert r.pos == len(data)
        return dict(zip(ids, subids))

    def split(data, ids):
        if len(ids) == 1:
            return {ids[0]: data}
        stripes = data[-1]
        end = len(data) - 1 - 4 * stripes * len(ids)
        r = Reader(data[end:-1])
        parts = [bytearray() for _ in ids]
        cursor = 0
        for _ in range(stripes):
            running = 0
            for part in parts:
                running += r.i32()
                assert running >= 0 and cursor + running <= end
                part.extend(data[cursor : cursor + running])
                cursor += running
        assert cursor == end
        return dict(zip(ids, map(bytes, parts)))

    def enum(data):
        r = Reader(data)
        result = {}
        info = {}
        while True:
            op = r.u8()
            if op == 0:
                break
            if op in [1, 2]:
                info[op] = r.u8()
            elif op == 3:
                info[op] = r.text()
            elif op == 4:
                info[op] = r.i32()
            elif op in [5, 6]:
                for _ in range(r.u16()):
                    key = r.u32()
                    result[key] = r.text() if op == 5 else r.i32()
            else:
                raise ValueError(op)
        assert r.pos == len(data)
        return {"info": info, "rows": result}

    refs = reference(group(255, 17))
    enums = {}
    for groupid in [5]:
        files = split(group(17, groupid), refs[groupid])
        for enumid in [1345, 1347, 1349, 1350, 1351]:
            enums[enumid] = enum(files[enumid & 255])
            (out / f"enum-{enumid}.json").write_text(
                json.dumps(enums[enumid], indent=2)
            )
    text = subprocess.check_output(
        [
            "git",
            "-C",
            str(repo),
            "show",
            f"{f.REVISION}:dumps/530/music_location_unlocks.txt",
        ]
    ).decode()
    old = {}
    for row in text.splitlines():
        archive = int(row.split("fileId=", 1)[1].split(",", 1)[0])
        name = row.split(", name=", 1)[1].split(", unlock=", 1)[0]
        if name.strip():
            old.setdefault(archive, name)
    names = enums[1345]["rows"]
    ids = enums[1351]["rows"]
    catalog = {}
    for key, archive in ids.items():
        name = names.get(key, "")
        if name.strip():
            catalog.setdefault(
                archive,
                {
                    "id": archive,
                    "list_index": key,
                    "name": name,
                    "unlock_hint": enums[1349]["rows"].get(key),
                },
            )
    report = {
        "revision": f.REVISION,
        "selected_groups": records,
        "enum_counts": {key: len(value["rows"]) for key, value in enums.items()},
        "mapped_rows": len(ids),
        "mapped_distinct_files": len(set(ids.values())),
        "named_rows": sum(bool(names.get(key, "").strip()) for key in ids),
        "named_distinct_files": len(catalog),
        "named_missing_from_text": [
            value for key, value in catalog.items() if key not in old
        ],
        "text_missing_from_cache": [
            {"id": key, "name": value}
            for key, value in old.items()
            if key not in catalog
        ],
        "name_disagreements": [
            {"id": key, "text": old[key], "cache": value["name"]}
            for key, value in catalog.items()
            if key in old and value["name"] != old[key]
        ],
        "blank_distinct_files": sorted(
            {archive for key, archive in ids.items() if not names.get(key, "").strip()}
        ),
        "all_catalog": list(catalog.values()),
    }
    (out / "metadata-manifest.json").write_text(json.dumps(report, indent=2))
    print(
        json.dumps(
            {
                key: value
                for key, value in report.items()
                if key not in ["selected_groups", "all_catalog"]
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
