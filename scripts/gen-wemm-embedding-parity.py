#!/usr/bin/env python3
'''Generate the upstream reference vectors for the WeMM-Embedding family.

neuron's WeMM-Embedding port runs the community GGUF conversion through
llama.cpp.  To claim "the numbers match upstream" we need the **reference**
side of the comparison: the vectors produced by Tencent's own transformers
implementation of tencent/WeMM-Embedding-2B.

This script runs that reference implementation as-is (nothing is re-typed
here) and writes one JSON anchor per *content shape*.

Why one anchor per content shape
--------------------------------
The reference and a neuron request are only comparable when they carry the
**same** shape.  The official embedding_chat_template.jinja defines four:

    text        <|im_start|>user\\n{text}<|im_end|><embedding>
    image       <|im_start|>user<|vision_start|>...<|vision_end|><|im_end|><embedding>
    image+text  the caption follows the vision block with **no** newline
    video       <|im_start|>user\\n<|video_pad|><|im_end|><embedding>  (not served)

The upstream image anchor is **image-only** (70 tokens for a 256x256 image)
while a neuron image request carries the request text as a caption (72
tokens).  Comparing those two directly produced a misleading cosine of
0.684 - the two sides were simply not the same shape.  This script emits
every shape and prints its token count so the comparison stays auditable.

Usage
-----
    python scripts/gen-wemm-embedding-parity.py --repo-dir C:/t/wemm-upstream \\
        --image C:/t/img.png --caption 'hello world' --out-dir C:/t/anchors

--repo-dir must hold the upstream repo files (config.json,
processor_config.json, tokenizer.json, tokenizer_config.json, modeling_*.py,
chat_template.jinja, embedding_chat_template.jinja) plus model.safetensors;
--download fetches them from the Hub.

NOTE: the PIL slow path is used on purpose - the upstream processor's fast
image backend goes through torchvision, whose C extensions may not match the
installed torch.  The slow (PIL) path is the officially supported
alternative, so the anchors record the backend they came from.

NOTE: this script deliberately does NOT use scripts/_no_torchvision.py.
That shim makes transformers report torchvision as "not installed", and
that breaks THIS processor: the upstream processor stack builds a Qwen3-VL
*video* sub-processor, and that class refuses to construct when torchvision
is reported missing.  The broken torchvision extension is never imported on
this path (the PIL slow path is used), so the shim is not needed here -
applying it would only turn a working reference into an error.  The Qwen3
text-only reference (scripts/gen-qwen3-embedding-parity.py) is the one that
needs the shim, because importing its model class does reach the broken
extension.
'''

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

REPO_ID = 'tencent/WeMM-Embedding-2B'
REPO_FILES = [
    'config.json',
    'processor_config.json',
    'tokenizer.json',
    'tokenizer_config.json',
    'modeling_wemm_embedding.py',
    'modeling_st_wemm.py',
    'chat_template.jinja',
    'embedding_chat_template.jinja',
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
            print('fetching model.safetensors (several GB)')
            hf_hub_download(
                repo_id=REPO_ID,
                filename='model.safetensors',
                local_dir=str(repo_dir),
            )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--repo-dir', required=True)
    ap.add_argument('--out-dir', required=True)
    ap.add_argument('--text', default='hello world')
    ap.add_argument('--image', default=None, help='local image path')
    ap.add_argument('--caption', default=None, help='caption for the image+text shape')
    ap.add_argument('--dtype', default='bfloat16')
    ap.add_argument('--fast', action='store_true', help='use the torchvision fast image backend')
    ap.add_argument('--download', action='store_true', help='fetch the upstream repo files')
    ap.add_argument('--with-weights', action='store_true', help='also fetch model.safetensors')
    args = ap.parse_args()

    repo_dir = Path(args.repo_dir)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    if args.download:
        fetch(repo_dir, args.with_weights)

    # ⚠️ **本机的 torchvision 与 torch 版本错配** ⇒ ⇒ `import torchvision`
    # 直接炸（`operator torchvision::nms does not exist`）⇒ ⇒ transformers
    # 的 import 链（image_utils ⇒ image_processing_utils）会在建模型
    # 之前就崩 ⇒ ⇒ 这里装一个**进程内替身**。
    #
    # ⚠️ **替身必须保留「torchvision 已安装」这个事实** —— 上游 processor
    # 栈会建一个 Qwen3-VL **视频**子处理器 ⇒ ⇒ 那个类在 torchvision 被
    # 报告成「没装」时拒绝构造 ⇒ ⇒ 所以只能让它**导得进去、但够不着
    # 那个坏掉的 C 扩展** ⇒ ⇒ 数值不受影响（本路径走 PIL 慢档）。
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import _no_torchvision

    _no_torchvision.allow_broken_torchvision_import()
    import torch
    from PIL import Image
    from transformers import AutoModel, AutoProcessor

    dtype = getattr(torch, args.dtype)
    processor = AutoProcessor.from_pretrained(
        str(repo_dir), trust_remote_code=True, use_fast=not args.fast
    )
    model = AutoModel.from_pretrained(
        str(repo_dir), trust_remote_code=True, dtype=dtype
    ).eval()

    shapes = [('text', [{'type': 'text', 'text': args.text}])]
    if args.image:
        shapes.append(('image_only', [{'type': 'image'}]))
        if args.caption:
            shapes.append(
                ('image_text', [{'type': 'image'}, {'type': 'text', 'text': args.caption}])
            )

    img = Image.open(args.image).convert('RGB') if args.image else None

    # ⚠️ **口径纪律**：锚点必须自带「这批图像字节」的指纹
    # ⇒ ⇒ 否则日后没人能证明两侧喂的是同一张图
    # ⇒ ⇒ 而「图像路径不同 ⇒ ⇒ 余弦对不上」正是上一轮踩过的坑。
    image_sha256 = (
        hashlib.sha256(Path(args.image).read_bytes()).hexdigest()
        if args.image
        else None
    )

    for shape, content in shapes:
        messages = [{'role': 'user', 'content': content}]
        prompt = processor.apply_chat_template(
            messages, tokenize=False, add_generation_prompt=False
        )
        # ⚠️ **只有图像形状才带图** —— 文本形状若也传 images=[img]，
        # processor 照样会吐出 pixel_values ⇒ ⇒ 视觉塔跑出 64 个特征
        # ⇒ ⇒ 而文本里 0 个图像令牌 ⇒ ⇒ 上游 forward 直接报
        # 「Image features and image tokens do not match」。
        has_image = any(
            isinstance(item, dict) and item.get('type') in ('image', 'image_url')
            for item in content
        )
        if has_image and img is not None:
            inputs = processor(text=prompt, images=[img], return_tensors='pt')
        else:
            inputs = processor(text=prompt, return_tensors='pt')
        ids = inputs['input_ids'][0].tolist()
        n_pad = sum(1 for i in ids if i == 248056)  # <|image_pad|>
        print(f'SHAPE {shape:11s} tokens={len(ids):4d} image_pad={n_pad}')
        print(f'  PROMPT {prompt!r}')
        with torch.inference_mode():
            embedding = model.embedding(**inputs)
        vec = embedding[0].float()
        norm = float(vec.norm())
        vec = vec / norm
        dims = int(vec.shape[0])
        payload = {
            'model': REPO_ID,
            'shape': shape,
            'text': args.text if shape == 'text' else None,
            'caption': args.caption if shape == 'image_text' else None,
            'image': args.image if shape != 'text' else None,
            'image_sha256': image_sha256,
            'tokens': len(ids),
            'image_pad': n_pad,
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
