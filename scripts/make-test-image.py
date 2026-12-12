#!/usr/bin/env python3
'''Deterministic test image for the WeMM-Embedding parity recipe.

WHY THIS EXISTS
--------------
The parity recipe compares neuron's GGUF path against Tencent's own
transformers implementation.  That comparison is only meaningful when both
sides feed **the same image bytes** into their respective preprocessors.

A hand-made PNG is not reproducible: the bytes differ from run to run and
from machine to machine, so the anchors stop being auditable.  This script
therefore synthesises the image from pure arithmetic (no RNG, no clock, no
metadata chunk) and prints its SHA-256, so the recipe can assert
"the very same bytes" before comparing.

It writes the PNG with the standard library only (zlib + struct) so it needs
no Pillow and cannot be broken by a Pillow upgrade.

Usage
-----
    python scripts/make-test-image.py --out C:/t/emb-verify/test-image.png
    python scripts/make-test-image.py --out C:/t/emb-verify/test-image.png --check

--check re-generates the image and compares the SHA-256 with the file on
disk instead of overwriting it.
'''

from __future__ import annotations

import argparse
import hashlib
import struct
import sys
import zlib
from pathlib import Path

PNG_SIGNATURE = bytes([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])


def _chunk(kind: bytes, payload: bytes) -> bytes:
    return (
        struct.pack('>I', len(payload))
        + kind
        + payload
        + struct.pack('>I', zlib.crc32(kind + payload) & 0xFFFFFFFF)
    )


def build_pixels(size: int) -> bytes:
    '''Build the raw RGB scanlines (filter byte 0 + 3 bytes per pixel).'''
    # ⚠️ The palette is fixed on purpose: a fixed set of saturated patches
    # plus a gradient gives the vision tower real edges and colour
    # statistics to work on, while staying 100% deterministic.
    patches = [
        (200, 40, 40),
        (40, 200, 60),
        (50, 80, 220),
        (235, 200, 40),
        (30, 200, 200),
        (220, 60, 190),
        (245, 245, 245),
        (25, 25, 30),
        (150, 150, 160),
    ]
    rows = bytearray()
    cell_edge = size // 3
    for y in range(size):
        rows.append(0)  # filter type 0 (None) for every scanline
        for x in range(size):
            # background: vertical gradient, integer arithmetic only
            t = y * 255 // max(1, size - 1)
            r = 20 + (t * 180 // 255)
            g = 26 + (t * 170 // 255)
            b = 44 + (t * 120 // 255)
            # 3x3 grid of solid patches (the last cell keeps the gradient)
            cell_y = y * 3 // size
            cell_x = x * 3 // size
            cell = cell_y * 3 + cell_x
            if cell < len(patches):
                r, g, b = patches[cell]
                # ⚠️ a 2px black frame around every patch keeps the edges
                # crisp for the vision tower (and for a human eye)
                if (x - cell_x * cell_edge) < 2 or (y - cell_y * cell_edge) < 2:
                    r = g = b = 12
            rows += bytes((r, g, b))
    return bytes(rows)


def build_png(size: int) -> bytes:
    raw = build_pixels(size)
    header = struct.pack('>IIBBBBB', size, size, 8, 2, 0, 0, 0)  # 8-bit RGB
    # ⚠️ zlib level 9 and a fixed encoder => byte-identical output every run
    idat = zlib.compress(raw, 9)
    return (
        PNG_SIGNATURE
        + _chunk(b'IHDR', header)
        + _chunk(b'IDAT', idat)
        + _chunk(b'IEND', b'')
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', required=True, help='output PNG path')
    ap.add_argument('--size', type=int, default=256, help='edge length (default 256)')
    ap.add_argument('--check', action='store_true', help='verify instead of writing')
    args = ap.parse_args()

    png = build_png(args.size)
    digest = hashlib.sha256(png).hexdigest()
    out = Path(args.out)

    if args.check:
        if not out.exists():
            print(f'MISSING {out}')
            return 1
        on_disk = out.read_bytes()
        same = on_disk == png
        print(f'CHECK {out} same={same} disk_sha256={hashlib.sha256(on_disk).hexdigest()}')
        print(f'  expected_sha256={digest}')
        return 0 if same else 1

    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(png)
    print(f'WROTE {out} bytes={len(png)} size={args.size}x{args.size} sha256={digest}')
    return 0


if __name__ == '__main__':
    sys.exit(main())