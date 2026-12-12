#!/usr/bin/env python3
'''Generate the upstream reference vectors for Qwen3-Embedding.

WHY THIS EXISTS
--------------
The WeMM family has scripts/gen-wemm-embedding-parity.py; the sibling
family needs the same treatment, otherwise "neuron matches upstream" would
be a claim about one family only.

Everything here is the **official** recipe, read off the official repo:

    prompt (query, with a task description):
        f'Instruct: {task_description}\nQuery:{query}'      <- no space
    prompt (plain query):
        query
    pooling: last token
    output: L2 normalised

Both facts are also stated by the model's own sentence-transformers
metadata (1_Pooling/config.json has pooling_mode_lasttoken = true and
config_sentence_transformers.json carries the exact query prompt), so the
recipe is not taken from a blog.

Usage
-----
    python scripts/gen-qwen3-embedding-parity.py \
        --repo-dir C:/path/to/Qwen3-Embedding-0.6B \
        --text 'hello world' \
        --task 'Given a web search query, retrieve relevant passages that answer the query' \
        --out-dir C:/t/emb-verify/anchors-qwen3

--repo-dir may point at a local snapshot (the official weights are already
in the local Hugging Face cache on this machine); --download fetches them.
'''

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REPO_ID = 'Qwen/Qwen3-Embedding-0.6B'
REPO_FILES = [
    'config.json',
    'tokenizer.json',
    'tokenizer_config.json',
    'vocab.json',
    'merges.txt',
    'config_sentence_transformers.json',
    '1_Pooling/config.json',
]


def fetch(repo_dir: Path, with_weights: bool) -> None:
    try:
        from huggingface_hub import hf_hub_download
    except ImportError:
        raise SystemExit(
            'huggingface_hub is required for --download (pip install huggingface_hub)'
        )
    repo_dir.mkdir(parents=True, exist_ok=True)
    for name in REPO_FILES:
        target = repo_dir / name
        if target.exists():
            continue
        print(f'fetching {name}')
        hf_hub_download(repo_id=REPO_ID, filename=name, local_dir=str(repo_dir))
    if with_weights:
        weight = repo_dir / 'model.safetensors'
        if not weight.exists():
            print('fetching model.safetensors (about 1.2 GB)')
            hf_hub_download(
                repo_id=REPO_ID,
                filename='model.safetensors',
                local_dir=str(repo_dir),
            )


def last_token_pool(last_hidden_states, attention_mask):
    '''The official last-token pooling (left padding aware).'''
    import torch

    left_padding = attention_mask[:, -1].sum() == attention_mask.shape[0]
    if left_padding:
        return last_hidden_states[:, -1]
    sequence_lengths = attention_mask.sum(dim=1) - 1
    batch_size = last_hidden_states.shape[0]
    return last_hidden_states[
        torch.arange(batch_size, device=last_hidden_states.device), sequence_lengths
    ]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--repo-dir', required=True)
    ap.add_argument('--out-dir', required=True)
    ap.add_argument('--text', default='hello world')
    ap.add_argument('--task', default=None, help='task description for the instruct shape')
    ap.add_argument('--dtype', default='float32')
    ap.add_argument('--download', action='store_true')
    ap.add_argument('--with-weights', action='store_true')
    args = ap.parse_args()

    repo_dir = Path(args.repo_dir)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    if args.download:
        fetch(repo_dir, args.with_weights)

    # ⚠️ **本机的 torchvision 与 torch 版本错配** ⇒ ⇒ `import torchvision`
    # 直接炸（`operator torchvision::nms does not exist`）⇒ ⇒ transformers
    # 的 import 链会在建模型之前就崩 ⇒ ⇒ 这里装一个**进程内替身**
    # ⇒ ⇒ 纯文本这条参考路径本来就用不到 torchvision 的图像解码
    # ⇒ ⇒ 不改环境、不改数值。
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import _no_torchvision

    _no_torchvision.allow_broken_torchvision_import()
    import torch
    from transformers import AutoModel, AutoTokenizer

    dtype = getattr(torch, args.dtype)
    tokenizer = AutoTokenizer.from_pretrained(str(repo_dir), padding_side='left')
    model = AutoModel.from_pretrained(str(repo_dir), dtype=dtype).eval()

    shapes = [('text', args.text)]
    if args.task:
        shapes.append(('text_instruct', args.text))

    for shape, text in shapes:
        if shape == 'text_instruct':
            prompt = f'Instruct: {args.task}' + chr(10) + 'Query:' + text
        else:
            prompt = text
        inputs = tokenizer(prompt, return_tensors='pt', padding=True, truncation=True)
        ids = inputs['input_ids'][0].tolist()
        print(f'SHAPE {shape:13s} tokens={len(ids):4d}')
        print(f'  PROMPT {prompt!r}')
        with torch.inference_mode():
            outputs = model(**inputs)
        vec = last_token_pool(outputs.last_hidden_state, inputs['attention_mask'])[0].float()
        norm = float(vec.norm())
        vec = vec / norm
        dims = int(vec.shape[0])
        payload = {
            'model': REPO_ID,
            'shape': shape,
            'text': text,
            'task': args.task if shape == 'text_instruct' else None,
            'prompt': prompt,
            'tokens': len(ids),
            'dims': dims,
            'l2': round(norm, 6),
            'vector': [round(float(v), 6) for v in vec.tolist()],
        }
        out = out_dir / f'anchor_{shape}.json'
        with open(out, 'w', encoding='utf-8') as fh:
            json.dump(payload, fh, ensure_ascii=False)
        print(f'  ANCHOR dims={dims} l2={norm:.6f} -> {out}')
    return 0


if __name__ == '__main__':
    sys.exit(main())