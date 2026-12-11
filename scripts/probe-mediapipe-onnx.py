#!/usr/bin/env python3
"""probe-mediapipe-onnx.py — 把 MediaPipe 的 TFLite 图转成 ONNX 并用 ONNX Runtime 实测。

用途（开发期工具）：回答「这些模型能不能变成 ONNX，从而跑在 neuron 现有的
ort（ONNX Runtime，C++）后端上，从而**不新增任何产品侧运行时**」。

前置：
  pip install -i https://pypi.tuna.tsinghua.edu.cn/simple tflite2onnx onnx onnxruntime numpy

用法：
  python scripts/probe-mediapipe-onnx.py --src <unpacked .task dir> --out <onnx dir>

读数归属：本机读数；转换成功与否取决于上游模型是不是 fp16/带 DENSIFY 算子。
"""
import argparse
import contextlib
import io
import json
import os
import statistics
import subprocess
import sys
import time

import numpy as np

GUESS = {
    "pose_detection": (1, 224, 224, 3),
    "pose_landmarks_detector": (1, 256, 256, 3),
    "pose_detector": (1, 224, 224, 3),
    "palm_detection_full": (1, 224, 224, 3),
    "palm_detection_lite": (1, 192, 192, 3),
    "hand_landmarks_detector": (1, 256, 256, 3),
    "hand_landmark": (1, 256, 256, 3),
    "hand_landmark_lite": (1, 256, 256, 3),
    "hand_roi_refinement": (1, 256, 256, 3),
    "hand_recrop": (1, 256, 256, 3),
    "face_detector": (1, 128, 128, 3),
    "face_detection_short_range": (1, 128, 128, 3),
    "face_landmarks_detector": (1, 28, 28, 3),
    "facemesh2_lite_iris_faceflag_2023_02_14": (1, 28, 28, 3),
    "face_blendshapes": (1, 56, 56, 3),
}

CONVERT = "import sys, tflite2onnx; tflite2onnx.convert(sys.argv[1], sys.argv[2])"


def quiet(fn, *a):
    bo, be = io.StringIO(), io.StringIO()
    try:
        with contextlib.redirect_stdout(bo), contextlib.redirect_stderr(be):
            fn(*a)
        return True, None
    except Exception as e:
        return False, "%s: %s" % (type(e).__name__, str(e)[:160].replace("\n", " | "))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", required=True, help="dir with .tflite files")
    ap.add_argument("--out", required=True, help="dir for .onnx files")
    ap.add_argument("--json", default=None, help="write a JSON report here")
    ap.add_argument("--threads", type=int, default=4)
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)

    import onnxruntime as ort

    so = ort.SessionOptions()
    so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
    so.intra_op_num_threads = args.threads
    so.inter_op_num_threads = 1

    report = {"threads": {"intra": args.threads, "inter": 1}, "graphs": {}}
    for name in sorted(os.listdir(args.src)):
        if not name.endswith(".tflite"):
            continue
        base = name[:-len(".tflite")]
        src = os.path.join(args.src, name)
        dst = os.path.join(args.out, base + ".onnx")
        rec = {"tflite_bytes": os.path.getsize(src)}
        t0 = time.time()
        ok, err = quiet(subprocess.run, [sys.executable, "-c", CONVERT, src, dst],
                        capture_output=True, timeout=150)
        rec["convert_ok"] = bool(ok and os.path.exists(dst))
        rec["convert_s"] = round(time.time() - t0, 1)
        if not rec["convert_ok"]:
            p = subprocess.run([sys.executable, "-c", CONVERT, src, dst],
                               capture_output=True, timeout=150)
            rec["convert_err"] = (p.stderr.decode("utf-8", "replace").strip().splitlines() or [""])[-1][:200]
        else:
            rec["onnx_bytes"] = os.path.getsize(dst)
            try:
                sess = ort.InferenceSession(dst, so, providers=["CPUExecutionProvider"])
                g = GUESS.get(base, (1, 3, 224, 224))
                feed = {}
                for i in sess.get_inputs():
                    shape = [d if isinstance(d, int) and d > 0 else None for d in i.shape]
                    if len(shape) != len(g) or any(s is None for s in shape):
                        shape = list(g)
                    dt = np.float32 if "float" in i.type else np.uint8
                    arr = np.random.rand(*shape)
                    feed[i.name] = (arr * 255).astype(dt) if dt == np.uint8 else arr.astype(dt)
                sess.run(None, feed)
                ts = []
                for _ in range(10):
                    a = time.perf_counter()
                    sess.run(None, feed)
                    ts.append((time.perf_counter() - a) * 1000)
                ts.sort()
                rec["ort_p50_ms"] = round(statistics.median(ts), 2)
                rec["inputs"] = [(i.name, list(i.shape)) for i in sess.get_inputs()]
                rec["outputs"] = [(o.name, list(o.shape)) for o in sess.get_outputs()]
            except Exception as e:
                rec["ort_error"] = str(e)[:200]
        report["graphs"][name] = rec
        print("%-46s ok=%-6s onnx=%-10s p50=%-7s %s" % (
            name, rec["convert_ok"], rec.get("onnx_bytes", "-"), rec.get("ort_p50_ms", "-"),
            (rec.get("convert_err") or rec.get("ort_error") or "")[:80]), flush=True)

    if args.json:
        with open(args.json, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=2)
        print("report written:", args.json)


if __name__ == "__main__":
    main()
