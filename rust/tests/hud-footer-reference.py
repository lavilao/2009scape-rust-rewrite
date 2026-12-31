#!/usr/bin/env python3
"""Compute the footer golden checksum from locally decoded original sprites.

Input is the selected output of cache-hud-effects-fetch.py. This independent
renderer follows interface 751, script 178 and Font.renderParagraphAlpha. It
reads only index-8 sprites and index-13 font metrics. No network or music input.
"""

import argparse
from pathlib import Path
import struct


def sprites(data):
    count = int.from_bytes(data[-2:], 'big')
    header = len(data) - 7 - count * 8
    colors = data[header + 4] + 1
    dimensions = struct.unpack_from('>' + 'H' * count * 4, data, header + 5)
    start = header + 3 - colors * 3
    palette = [0] + [int.from_bytes(data[start + n * 3:start + n * 3 + 3], 'big') or 1
                     for n in range(colors - 1)]
    result = []
    position = 0
    for i in range(count):
        ox, oy, w, h = (dimensions[j * count + i] for j in range(4))
        flags = data[position]
        position += 1
        planes = []
        for _ in range(1 + bool(flags & 2)):
            raw = data[position:position + w * h]
            position += w * h
            planes.append([raw[x * h + y] if flags & 1 else raw[y * w + x]
                           for y in range(h) for x in range(w)])
        result.append((ox, oy, w, h, planes[0], planes[1] if flags & 2 else None))
    return palette, result


def checksum(directory, legacy_labels=False):
    packs = {i: sprites((directory / f'index-8-group-{i}.bin').read_bytes())
             for i in [494, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025]}
    metrics = (directory / 'index-13-group-494.bin').read_bytes()
    assert len(metrics) == 257, 'This reference renderer expects simple p11_full metrics'
    glyphs = packs[494][1]
    line_height = metrics[256]
    top = line_height - min(g[1] for g in glyphs if g[3])
    bottom = max(g[1] + g[3] for g in glyphs) - line_height
    checksum = 0xcbf29ce484222325
    for width in (519, 428):
        for selected in range(7):
            for hovered in (None, selected, 7):
                for private in range(3):
                    pixels = [0] * (width * 23)

                    def pixel(x, y, color):
                        if 0 <= x < width and 0 <= y < 23:
                            pixels[y * width + x] = color

                    def image(group, x, y, w, h):
                        palette, children = packs[group]
                        _, _, sw, sh, indices, alpha = children[0]
                        assert alpha is None or all(a == 255 for a in alpha)
                        for dy in range(h):
                            for dx in range(w):
                                index = indices[(dy * sh // h) * sw + dx * sw // w]
                                if index:
                                    pixel(x + dx, y + dy, 0xff000000 | palette[index])

                    def text(label, x, y, w, h, color, centered=True):
                        cursor = x + (w - sum(metrics[c] for c in label.encode('ascii'))) // 2
                        baseline = y + top + (int((h - top - bottom) / 2) if centered else 0)
                        for c in label.encode('ascii'):
                            ox, oy, gw, gh, mask, _ = glyphs[c]
                            for dx, dy, ink in ((1, 1, 0xff000000), (0, 0, color)):
                                for row in range(gh):
                                    for col in range(gw):
                                        if mask[row * gw + col]:
                                            pixel(cursor + ox + col + dx,
                                                  baseline - line_height + oy + row + dy, ink)
                            cursor += metrics[c]

                    image(1018, 0, 0, width, 23)
                    unread = selected % 6 + 1 if selected else None
                    for i, label in enumerate(('All', 'Game', 'Public', 'Private', 'Clan',
                                               'Trade', 'Assist', 'Report Abuse')):
                        x = (5 + i * 57) * width // 519
                        right = (515 if i == 7 else 61 + i * 57) * width // 519
                        w = right - x
                        if i == 7:
                            group = 1025 if hovered == i else 1024
                        elif selected == i:
                            group = 1023 if hovered == i else 1022
                        elif hovered == i:
                            group = 1020
                        else:
                            group = 1021 if unread == i else 1019
                        image(group, x, 1, w, 22)
                        if 2 <= i <= 6:
                            text(label, x, 1, w, 11, 0xffffffff)
                            if i == 3:
                                mode, color = (('On', 0xff00ff00), ('Friends', 0xffffff00),
                                               ('Off', 0xffff0000))[private]
                            elif legacy_labels:
                                mode, color = 'N/A', 0xffb4ae9f
                            elif i == 6:
                                mode, color = 'Off', 0xffff0000
                            else:
                                mode, color = 'On', 0xff00ff00
                            text(mode, x, 12, w, 11, color, False)
                        else:
                            text(label, x, 1, w, 22, 0xffffffff)
                    for value in pixels:
                        for byte in value.to_bytes(4, 'big'):
                            checksum = ((checksum ^ byte) * 0x100000001b3) & ((1 << 64) - 1)
    return checksum


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--legacy-labels', action='store_true')
    args = parser.parse_args()
    print(f'{checksum(args.directory, args.legacy_labels):016x}')
