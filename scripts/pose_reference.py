#!/usr/bin/env python3
"""pose_reference.py —— 骨骼能力的**独立参考实现**（对拍用，不是产品代码）。

为什么需要它：Rust 侧的仿射裁片、SimCC 解码、检测框解码如果写错，**不会崩**，
只会给出「一份看着挺合理的骨架」（设计文档风险表第 1 条）。所以判据必须是
「固定图片 → 与参考实现比对，超差响亮失败」。

这份参考**尽量不自己实现算法**：
  * 检测：rtmlib 0.0.16 的 YOLOX 类（Apache-2.0，官方 YOLOX 口径）；
  * 顶向下仿射：rtmlib 的 bbox_xyxy2cs / top_down_affine（内部走
    cv2.getAffineTransform + cv2.warpAffine）；
  * 只有两处按上游真源**自己写**（并注明出处）：
      - SimCC 解码 = mmpose-1.3.2 的 get_simcc_maximum（分数取 min）；
      - 通道序与归一化：姿态图喂 **RGB**（实测置信度 0.83；BGR 只有 0.50）。

用法：
  python scripts/pose_reference.py --pose <model.onnx> --detector <detector.onnx> \
      --image <pose.jpg> --out assets/pose-reference-posejpg.json \
      --simcc-out assets/pose-simcc-golden.json --affine-out assets/pose-affine-golden.json

读数归属：这是**本机**读数（开发机），不是 Fold 5 的，也不是上游公布值。
"""
import argparse
import json
import os
import sys
import time

import cv2
import numpy as np


def add_rtmlib(path):
    if path and path not in sys.path:
        sys.path.insert(0, path)


def get_simcc_maximum(simcc_x, simcc_y):
    """mmpose-1.3.2 的 mmpose/codecs/utils/post_processing.py::get_simcc_maximum。

    逐点 argmax（并列取第一个）＋ 分数取 **min(max_x, max_y)**；分数 ≤ 0 判不存在。
    """
    n, k, wx = simcc_x.shape
    _, _, wy = simcc_y.shape
    sx = simcc_x.reshape(n * k, -1)
    sy = simcc_y.reshape(n * k, -1)
    x_locs = np.argmax(sx, axis=1)
    y_locs = np.argmax(sy, axis=1)
    locs = np.stack((x_locs, y_locs), axis=-1).astype(np.float32)
    max_x = np.amax(sx, axis=1)
    max_y = np.amax(sy, axis=1)
    vals = np.minimum(max_x, max_y)
    locs[vals <= 0.0] = -1
    return locs.reshape(n, k, 2), vals.reshape(n, k)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pose", required=True)
    ap.add_argument("--detector", default="")
    ap.add_argument("--image", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--simcc-out", default="")
    ap.add_argument("--affine-out", default="")
    ap.add_argument("--rtmlib", default="")
    ap.add_argument("--input-size", type=int, nargs=2, default=[288, 384])
    ap.add_argument("--split-ratio", type=float, default=2.0)
    ap.add_argument("--padding", type=float, default=1.25)
    ap.add_argument("--det-score", type=float, default=0.5)
    ap.add_argument("--det-nms", type=float, default=0.45)
    args = ap.parse_args()

    add_rtmlib(args.rtmlib)
    import onnxruntime as ort
    from rtmlib.tools.pose_estimation.pre_processings import (
        bbox_xyxy2cs,
        top_down_affine,
    )

    mean = np.array([123.675, 116.28, 103.53], np.float32)
    std = np.array([58.395, 57.12, 57.375], np.float32)
    w_in, h_in = args.input_size

    bgr = cv2.imread(args.image)
    if bgr is None:
        raise SystemExit("cannot read " + args.image)
    img_h, img_w = bgr.shape[:2]
    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)

    # ---- 检测（rtmlib 的 YOLOX 类）------------------------------------
    boxes = []
    dropped_non_person = []
    det_ms = None
    if args.detector:
        from rtmlib.tools.object_detection.yolox import YOLOX

        # ⚠️ rtmlib / DWPose 的 `det_mode="human"` **只返回框、不分类别** ——
        # 它的 multiclass_nms 是逐类跑完再拼起来的 ⇒ ⇒ 那份框里可能混着非人的
        # 物体（本图实测：第二枚是 COCO 第 37 类 surfboard，person 分数 0.0）。
        # 骨骼能力只要人 ⇒ ⇒ 这里用 `multiclass` 模式拿类别，只把 person（第 0 类）
        # 交给姿态图，其余的记进 `dropped_non_person` 当证据。
        det = YOLOX(
            args.detector,
            model_input_size=(640, 640),
            nms_thr=args.det_nms,
            score_thr=args.det_score,
            backend="onnxruntime",
            device="cpu",
            det_mode="multiclass",
        )
        t0 = time.perf_counter()
        raw_boxes, cls_inds = det(bgr)
        det_ms = (time.perf_counter() - t0) * 1000.0
        for b, c in zip(raw_boxes, cls_inds):
            entry = [float(v) for v in b[:4]]
            if int(c) == 0:
                boxes.append(entry)
            else:
                dropped_non_person.append(
                    {
                        "box": entry,
                        "class_id": int(c),
                        "class_name": YOLOX.COCO_CLASSES[int(c)],
                    }
                )
    if not boxes:
        boxes = [[0.0, 0.0, float(img_w), float(img_h), 1.0]]

    sess = ort.InferenceSession(args.pose, providers=["CPUExecutionProvider"])

    persons = []
    simcc_samples = []
    affine_dump = None
    for box in boxes:
        x1, y1, x2, y2 = box[:4]
        center, scale = bbox_xyxy2cs(np.array([x1, y1, x2, y2], np.float32), padding=args.padding)
        # ⚠️ 上游的 top_down_affine 内部按目标宽高比修正 scale 并做 cv2 仿射。
        crop, scale_fixed = top_down_affine((w_in, h_in), scale, center, rgb)
        x = (crop.astype(np.float32) - mean) / std
        x = np.ascontiguousarray(x.transpose(2, 0, 1)[None], dtype=np.float32)
        t0 = time.perf_counter()
        simcc_x, simcc_y = sess.run(None, {sess.get_inputs()[0].name: x})
        pose_ms = (time.perf_counter() - t0) * 1000.0
        locs, vals = get_simcc_maximum(simcc_x, simcc_y)
        kpts = locs[0] / args.split_ratio
        kpts = kpts / np.array([w_in, h_in], np.float32) * scale_fixed + center - scale_fixed / 2

        persons.append(
            {
                "bbox": [x1, y1, x2 - x1, y2 - y1],
                "det_score": box[4] if len(box) > 4 else None,
                "pose_ms": round(pose_ms, 2),
                "keypoints": [[round(float(p[0]), 3), round(float(p[1]), 3), round(float(s), 4)]
                              for p, s in zip(kpts, vals[0])],
            }
        )

        if affine_dump is None:
            # 仿射矩阵（上游三点式）+ 裁片中心 8×8 块（供 Rust 侧比 warp）。
            from rtmlib.tools.pose_estimation.pre_processings import get_warp_matrix

            mat = get_warp_matrix(center, scale_fixed, 0, output_size=(w_in, h_in))
            cy0, cx0 = h_in // 2 - 4, w_in // 2 - 4
            patch = crop[cy0:cy0 + 8, cx0:cx0 + 8].astype(np.float32)
            affine_dump = {
                "input_size": [w_in, h_in],
                "padding": args.padding,
                "bbox_xywh": [x1, y1, x2 - x1, y2 - y1],
                "center": [float(center[0]), float(center[1])],
                "scale": [float(scale_fixed[0]), float(scale_fixed[1])],
                "matrix": [[float(v) for v in row] for row in mat],
                "center_patch_rgb": [[[round(float(v), 4) for v in px] for px in row]
                                     for row in patch],
            }

        if not simcc_samples:
            for src in (0, 5, 91, 112):
                simcc_samples.append(
                    {
                        "source_index": src,
                        "simcc_x": [round(float(v), 6) for v in simcc_x[0, src]],
                        "simcc_y": [round(float(v), 6) for v in simcc_y[0, src]],
                        "expected": {
                            "x": float(locs[0, src, 0] / args.split_ratio),
                            "y": float(locs[0, src, 1] / args.split_ratio),
                            "score": float(min(float(vals[0, src]), 1.0)),
                        },
                    }
                )

    out = {
        "probe": "pose reference (rtmlib YOLOX + rtmlib affine + mmpose SimCC decode)",
        "image": os.path.basename(args.image),
        "image_w": img_w,
        "image_h": img_h,
        "pose_input": {
            "w": w_in,
            "h": h_in,
            "simcc_split_ratio": args.split_ratio,
            "bbox_padding": args.padding,
            "mean_rgb": [float(v) for v in mean],
            "std_rgb": [float(v) for v in std],
        },
        "detector": {
            "score_thr": args.det_score,
            "nms_thr": args.det_nms,
            "mode": "rtmlib YOLOX det_mode=multiclass; only class 0 (person) is fed to the pose graph",
            "boxes": boxes,
            "dropped_non_person": dropped_non_person,
        },
        "detect_ms": None if det_ms is None else round(det_ms, 2),
        "persons": persons,
        "note": "x/y in ORIGINAL image pixels; confidence = min(simcc_x.max, simcc_y.max)",
    }
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False)
    print("wrote", args.out, "persons:", len(persons))

    if args.simcc_out:
        with open(args.simcc_out, "w", encoding="utf-8") as fh:
            json.dump(
                {
                    "note": "real simcc slices from the DWPose graph; expected = mmpose get_simcc_maximum (min score)",
                    "num_keypoints": int(simcc_x.shape[1]),
                    "split_ratio": args.split_ratio,
                    "samples": simcc_samples,
                },
                fh,
                ensure_ascii=False,
            )
        print("wrote", args.simcc_out, "samples:", len(simcc_samples))

    if args.affine_out and affine_dump:
        with open(args.affine_out, "w", encoding="utf-8") as fh:
            json.dump(affine_dump, fh, ensure_ascii=False)
        print("wrote", args.affine_out)


if __name__ == "__main__":
    main()