#!/usr/bin/env python3
"""Compare generated effects with a trusted local RT4 Java source tree, offline."""

import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path
from struct import pack
from tempfile import TemporaryDirectory

# Only byte reads, clearing a buffer and passing the resulting samples through
# are needed from the rest of the client. No cache, sound device or game files.
HARNESS = '''package rt4;
import java.nio.file.*;
import java.util.Arrays;
class Buffer {
    final byte[] data;
    int offset;
    Buffer(byte[] b) { data = b; }
    int g1() { return data[offset++] & 255; }
    int g2() { return (g1() << 8) | g1(); }
    int g4() { return (g2() << 16) | g2(); }
    int gsmarts() { return data[offset] < 0 ? g2() - 32768 : g1(); }
    int gsmart() { return data[offset] < 0 ? g2() - 49152 : g1() - 64; }
}
class ArrayUtils {
    static void clear(int[] a, int start, int n) { Arrays.fill(a, start, start+n, 0); }
}
class PcmSound {
    final byte[] samples;
    PcmSound(int rate, byte[] b, int start, int end) { samples = b; }
}
interface Js5 { byte[] fetchFile(int group, int file); }
class Compare {
    public static void main(String[] args) throws Exception {
        for (String file : args) {
            Buffer input = new Buffer(Files.readAllBytes(Paths.get(file)));
            SynthSound effect = new SynthSound(input);
            if (input.offset != input.data.length) throw new AssertionError(file);
            Files.write(Paths.get(file + ".pcm"), effect.toPcmSound().samples);
        }
    }
}
'''


def stages(points):
    return bytes([len(points)]) + b''.join(pack('>HH', *p) for p in points)


def envelope(wave, low, high, points):
    return pack('>Bii', wave, low, high) + stages(points)


def fixture(wave, duration=53, start=0, modulate=False, gate=False, filt=b'\0'):
    curve = [(0, 4000), (8192, 65535), (15446, 16766), (65535, 0)]
    data = envelope(wave, 1171, 53, curve) + envelope(1, 0, 0, curve)
    if modulate:
        for shape in [2, 3]:
            data += envelope(shape, 26, 77, curve) + envelope(1, 0, 0, curve)
    else:
        data += bytes(2)
    if gate:
        inverse = [(time, 65535 - level) for time, level in curve]
        data += envelope(1, 256, 311, curve) + envelope(1, 0, 0, inverse)
    else:
        data += bytes(1)
    # Delayed oscillators with narrow and wide signed pitch offsets. The
    # 20 ms delay exercises rounding at fractional samples per millisecond.
    data += bytes([85, 64, 0, 26, 50, 2, 17]) + pack('>H', 49152 + 88)
    data += bytes([20, 0, 11, 46])
    return data + pack('>HH', duration, start) + filt


def cases():
    for wave in range(1, 5):
        yield f'wave-{wave}', [fixture(wave)]
    yield 'gate-and-modulation', [fixture(2, modulate=True, gate=True)]
    yield 'clipping-and-offset', [fixture(1, start=18)] * 3 + [fixture(4, start=9)]
    yield 'too-short', [fixture(1, duration=9)]
    yield 'long-instrument', [fixture(2, duration=6500)]
    yield 'wide-end-offset', [fixture(1, duration=1000, start=65000)]
    yield 'fixed-filter', [fixture(3, filt=pack('>BHHBHH', 0x10, 90, 90, 0, 3891, 4991))]
    for mask in (0x01, 0x20, 0x12, 0x44):
        # Sweep one pair in each populated bank. Remaining pairs stay fixed.
        sweep = (1 if mask >> 4 else 0) | (16 if mask & 15 else 0)
        pairs = (mask >> 4) + (mask & 15) + (sweep >> 4) + (sweep & 15)
        filt = pack('>BHHB', mask, 1000, 3000, sweep)
        for i in range(pairs):
            filt += pack('>HH', 29100 + i * 543, 200 + i * 450)
        filt += stages([(0, 0), (11000, 65535), (65535, 1234)])
        yield f'sweep-{mask:02x}', [fixture(4, duration=155, filt=filt)]


def compare(source, work, effects=None, cargo_config=()):
    files = []
    for name in ('SynthSound', 'SynthInstrument', 'SynthFilter', 'SynthEnvelope'):
        path = work / (name + '.java')
        java = (source / path.name).read_text(encoding='utf-8')
        java = re.sub(r'import org\.openrs2\.[^;]+;', '', java)
        java = re.sub(r'@(?:Original\w+|Pc)\([^\n]*?\)(?=\s|$)', '', java)
        path.write_text(java, encoding='utf-8')
        files.append(path)
    runner = work / 'Compare.java'
    runner.write_text(HARNESS, encoding='utf-8')
    subprocess.run(['javac', '-proc:none', '-d', work, runner, *files], check=True, cwd=work)
    inputs = []
    for name, sounds in cases():
        path = work / (name + '.sfx')
        path.write_bytes(b''.join(sounds) + bytes(10 - len(sounds) + 4))
        inputs.append(path)
    generated = len(inputs)
    if effects is not None:
        supplied = sorted(effects.glob('*.sfx'))
        if not supplied:
            raise ValueError('effects directory contains no .sfx definitions')
        for index, original in enumerate(supplied):
            path = work / f'local-{index:04d}.sfx'
            shutil.copyfile(original, path)
            inputs.append(path)
    subprocess.run(['java', '-cp', work, 'rt4.Compare', *inputs], check=True, cwd=work)
    config_args = [arg for config in cargo_config for arg in ('--config', config)]
    subprocess.run(['cargo', 'test', '--locked', *config_args, '-p', 'rs2009-client', '--lib',
                    'audio::effects::synth::tests::java_samples', '--', '--ignored', '--exact'],
                   env={**os.environ, 'RS2009_SYNTH_FIXTURES': str(work)},
                   cwd=Path(__file__).resolve().parents[1], check=True)
    total = sum(p.stat().st_size for p in work.glob("*.pcm"))
    if int((work / 'matched').read_text()) != total:
        raise ValueError('Rust did not compare all generated samples')
    print(f'Matched {generated} generated and {len(inputs) - generated} local effects, {total} samples')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path, help='trusted local 2009Scape source checkout')
    parser.add_argument('--effects', type=Path,
                        help='local directory of authorized non-musical .sfx definitions')
    parser.add_argument('--cargo-config', action='append', default=[],
                        help='repeatable cargo configuration override')
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        compare(args.checkout / 'Client reference/client/src/main/java/rt4', Path(tmp),
                args.effects, args.cargo_config)
