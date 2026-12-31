#!/usr/bin/env python3
"""Compare the post-login RT4 framing tables with a local 2009Scape source tree."""

import argparse
import re
import sys
from pathlib import Path


def source(path):
    # The Java server annotates each row with the range of opcode numbers.
    return re.sub(r"//[^\n]*|/\*.*?\*/", "", path.read_text(encoding="utf-8"), flags=re.S)


def table(path, name):
    if path.suffix == ".rs":
        pattern = rf"\bconst\s+{name}\s*:\s*\[i16;\s*256\]\s*=\s*\[([^\]]*)\]\s*;"
    else:
        pattern = rf"\b{name}\s*=\s*(?:new\s+int\[\]\s*)?\{{([^}}]*)\}}\s*;"
    matches = re.findall(pattern, source(path))
    if len(matches) != 1:
        raise ValueError(f"{path} must define exactly one literal {name} array")
    values = matches[0].strip().split(",")
    if values[-1] == "":
        values.pop()
    if len(values) != 256 or any(not re.fullmatch(r"-?\d+", v.strip()) for v in values):
        raise ValueError(f"{path} {name} must contain 256 decimal lengths")
    return list(map(int, values))


def decoders(path):
    text = source(path)
    entries = re.findall(r"^\s*([A-Z][A-Z0-9_]*)\s*\(\s*(\d+)\s*\)\s*\{", text, re.M)
    handlers = re.findall(r"\boverride\s+fun\s+decode\s*\(", text)
    if not entries or len(entries) != len(handlers):
        raise ValueError(f"{path} must give one numeric opcode per decoder")
    names = {}
    for name, raw in entries:
        opcode = int(raw)
        if opcode > 255 or opcode in names:
            raise ValueError(f"{name} has a duplicate or out-of-range opcode {opcode}")
        names[opcode] = name
    return names


def audit(root):
    rust = Path(__file__).resolve().parents[1] / "crates/rs2009-protocol/src/rt4/sizes.rs"
    server = root / "Server/src/main/core/net"
    client = root / "Client reference/client/src/main/java/rt4"
    names = decoders(server / "packet/in/Decoders530.kt")
    errors = []
    unnamed = []
    for direction, path, name, labels in [
        ("FROM_CLIENT", server / "event/GameReadEvent.java", "PACKET_SIZES", names),
        ("FROM_SERVER", client / "Protocol.java", "PACKET_LENGTHS", {}),
    ]:
        actual, expected = table(rust, direction), table(path, name)
        for op, (size, reference) in enumerate(zip(actual, expected)):
            label = f"{direction} opcode {op} {labels.get(op, '')}".rstrip()
            if size != reference:
                errors.append(f"{label} Rust {size}, {name} {reference}")
            # Only unnamed server input slots may carry the unassigned sentinel.
            minimum = -3 if direction == "FROM_CLIENT" and op not in labels else -2
            if min(size, reference) < minimum or max(size, reference) > 32767:
                errors.append(f"{label} invalid length (Rust {size}, {name} {reference})")
            if direction == "FROM_CLIENT" and op not in labels and reference >= -2:
                unnamed.append(op)
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        return 1
    print(f"Matched 256 lengths in each direction. Checked {len(names)} named client opcodes.")
    if unnamed:
        print(f"{len(unnamed)} assigned client slots without Decoders530 entries", *unnamed)
    return 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path, help="directory containing Server and Client reference")
    try:
        sys.exit(audit(parser.parse_args().reference))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
