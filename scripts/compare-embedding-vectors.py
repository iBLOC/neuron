#!/usr/bin/env python3
'''Compare neuron vectors against the upstream reference anchors, value by value.

WHAT IT IS FOR
-------------
The parity recipe (scripts/gen-wemm-embedding-parity.py) produces the
**reference side** of the comparison: the vectors Tencent's own
transformers implementation produces.  This script is the **scoring side**:
it pairs those anchors with neuron's own probe output and prints the
cosine plus the absolute differences, shape by shape.

WHY THE SHAPE LABEL IS PART OF THE INTERFACE
------------------------------------------
The upstream image anchor is **image-only** while a neuron image request
carries the request text as a caption.  Comparing those two produced a
misleading cosine of 0.684 - the two sides were not the same shape.
So the shape label is an explicit argument on both sides (--anchor and
--probe): a pairing that the operator did not state cannot be scored, and
the script refuses to guess.

Usage
-----
    python scripts/compare-embedding-vectors.py \
        --anchor text=C:/t/emb-verify/anchors/anchor_text.json \
        --anchor image_only=C:/t/emb-verify/anchors/anchor_image_only.json \
        --probe text=C:/t/emb-verify/probe_text.txt \
        --probe image_only=C:/t/emb-verify/probe_image_only.txt

--probe takes a captured probe run (the file the probe wrote to stdout):

    NEURON_EMBEDDING_PROBE model=... dims=1024 l2=1.000000 prompt_tokens=12
    NEURON_EMBEDDING_PROBE_VEC 0.123456,-0.234567,...
'''

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path


def parse_pairs(items: list[str] | None, flag: str) -> dict:
    out: dict = {}
    for item in items or []:
        if '=' not in item:
            raise SystemExit(f'{flag} expects shape=path, got {item!r}')
        shape, path = item.split('=', 1)
        shape = shape.strip()
        if not shape or not path.strip():
            raise SystemExit(f'{flag} expects shape=path, got {item!r}')
        out[shape] = Path(path.strip())
    return out


def read_probe(path: Path):
    dims = None
    l2 = None
    tokens = None
    vec = None
    text = path.read_text(encoding='utf-8', errors='replace')
    for line in text.splitlines():
        line = line.strip()
        if line.startswith('NEURON_EMBEDDING_PROBE_VEC'):
            payload = line.split(' ', 1)[1] if ' ' in line else ''
            vec = [float(x) for x in payload.split(',') if x.strip()]
        elif line.startswith('NEURON_EMBEDDING_PROBE '):
            for field in line.split():
                if field.startswith('dims='):
                    dims = int(field[5:])
                elif field.startswith('l2='):
                    l2 = float(field[3:])
                elif field.startswith('prompt_tokens='):
                    tokens = int(field[14:])
    if vec is None:
        raise SystemExit(f'no NEURON_EMBEDDING_PROBE_VEC line in {path}')
    return dims, l2, tokens, vec


def cosine(a, b) -> float:
    dot = sum(x * y for x, y in zip(a, b))
    na = math.sqrt(sum(x * x for x in a))
    nb = math.sqrt(sum(y * y for y in b))
    if na == 0.0 or nb == 0.0:
        raise SystemExit('zero vector cannot be scored')
    return dot / (na * nb)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--anchor', action='append', metavar='SHAPE=PATH')
    ap.add_argument('--probe', action='append', metavar='SHAPE=PATH')
    ap.add_argument('--json-out', default=None, help='write the scores as JSON')
    args = ap.parse_args()

    anchors = parse_pairs(args.anchor, '--anchor')
    probes = parse_pairs(args.probe, '--probe')
    if not anchors or not probes:
        raise SystemExit('both --anchor and --probe are required')

    scores = {}
    for shape in sorted(set(anchors) | set(probes)):
        if shape not in anchors:
            print(f'{shape:12s} MISSING anchor (probe has no counterpart)')
            continue
        if shape not in probes:
            print(f'{shape:12s} MISSING probe (anchor has no counterpart)')
            continue
        a = json.loads(anchors[shape].read_text(encoding='utf-8'))
        dims, l2, tokens, vec = read_probe(probes[shape])
        ref = a['vector']
        if len(ref) != len(vec):
            print(f'{shape:12s} DIM MISMATCH neuron={len(vec)} upstream={len(ref)}')
            continue
        cos = cosine(vec, ref)
        diffs = [abs(x - y) for x, y in zip(vec, ref)]
        entry = {
            'shape': shape,
            'cosine': cos,
            'max_abs_diff': max(diffs),
            'mean_abs_diff': sum(diffs) / len(diffs),
            'dims': len(vec),
            'neuron_l2': l2,
            'neuron_prompt_tokens': tokens,
            'upstream_tokens': a.get('tokens'),
            'upstream_image_sha256': a.get('image_sha256'),
        }
        scores[shape] = entry
        dims_v = entry['dims']
        maxd = entry['max_abs_diff']
        meand = entry['mean_abs_diff']
        up_tokens = a.get('tokens')
        print(
            f'{shape:12s} dims={dims_v:5d} cos={cos:.8f} '
            f'max|d|={maxd:.6f} mean|d|={meand:.6f} '
            f'tokens neuron={tokens} upstream={up_tokens} l2={l2}'
        )

    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(scores, ensure_ascii=False, indent=2), encoding='utf-8'
        )
        print(f'WROTE {args.json_out}')
    return 0


if __name__ == '__main__':
    sys.exit(main())