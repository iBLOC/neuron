#!/usr/bin/env python3
"""probe-mediapipe-holistic.py — MediaPipe Holistic Landmarker 官方运行时的实测探针。

用途（开发期工具，不是产品代码）：
  1. 用**官方** MediaPipe Tasks 运行时跑一遍 holistic_landmarker.task，量出
     延迟、内存、线程数与输出点位数量；
  2. 产出一份**金标**（golden），供未来 Rust 侧解码实现做对拍。

前置（一次即可，装在隔离 venv 里，不要污染仓内环境）：
  python -m venv %TEMP%\mpvenv
  %TEMP%\mpvenv\Scripts\python -m pip install -i https://pypi.tuna.tsinghua.edu.cn/simple mediapipe==1.3.0 psutil

输入（默认从 %TEMP%\mpprobe 取，可用参数覆盖）：
  --task   holistic_landmarker.task   （13,683,609 B，sha256 E2DAB611…）
  --images pose.jpg portrait.jpg       （官方资产，mediapipe-assets 桶）

用法：
  python scripts/probe-mediapipe-holistic.py --out assets/mediapipe-holistic-golden.json

读数归属：这是**本机**（开发机）读数，**不是** neuron's，也不等于 MediaPipe 官方
公布值；它回答的是「官方运行时在这台机器上花多少时间与内存」。
"""
import argparse
import contextlib
import io
import json
import os
import platform
import statistics
import sys
import time

DEFAULT_WORK = os.path.join(os.environ.get("TEMP", "."), "mpprobe")


def peak_rss_mb():
    if platform.system() != "Windows":
        import resource
        return round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024, 1)
    import ctypes
    from ctypes import wintypes

    class PMC(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
                    ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                    ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                    ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t)]

    c = PMC()
    c.cb = ctypes.sizeof(PMC)
    k32 = ctypes.WinDLL("kernel32")
    if k32.K32GetProcessMemoryInfo(k32.GetCurrentProcess(), ctypes.byref(c), c.cb):
        return round(c.PeakWorkingSetSize / (1024 * 1024), 1)
    import psutil
    return round(psutil.Process().memory_info().rss / (1024 * 1024), 1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--task", default=os.path.join(DEFAULT_WORK, "holistic_landmarker.task"))
    ap.add_argument("--images", nargs="*", default=["pose.jpg", "portrait.jpg"])
    ap.add_argument("--work", default=DEFAULT_WORK)
    ap.add_argument("--out", default="assets/mediapipe-holistic-golden.json")
    ap.add_argument("--iters", type=int, default=15)
    ap.add_argument("--warmup", type=int, default=3)
    args = ap.parse_args()

    import mediapipe as mp
    from mediapipe.tasks.python.core import base_options as base_options_lib
    from mediapipe.tasks.python import vision
    import psutil

    proc = psutil.Process()
    out = {
        "probe": "mediapipe-holistic (official Tasks runtime)",
        "platform": platform.platform(),
        "python": sys.version.split()[0],
        "cpu_count": os.cpu_count(),
        "model_path": args.task,
    }

    opts = vision.HolisticLandmarkerOptions(
        base_options=base_options_lib.BaseOptions(model_asset_path=args.task),
        running_mode=vision.RunningMode.IMAGE,
        output_face_blendshapes=True,
        output_pose_segmentation_masks=False,
    )
    t0 = time.perf_counter()
    lm = vision.HolisticLandmarker.create_from_options(opts)
    out["model_load_ms"] = round((time.perf_counter() - t0) * 1000, 1)
    out["rss_after_load_mb"] = peak_rss_mb()
    out["images"] = {}

    for name in args.images:
        path = os.path.join(args.work, name)
        if not os.path.exists(path):
            print("skip (missing):", path, file=sys.stderr)
            continue
        img = mp.Image.create_from_file(path)
        for _ in range(args.warmup):
            lm.detect(img)
        ts = []
        for _ in range(args.iters):
            a = time.perf_counter()
            res = lm.detect(img)
            ts.append((time.perf_counter() - a) * 1000)
        ts.sort()
        entry = {
            "image": name,
            "image_w": img.width,
            "image_h": img.height,
            "latency_ms_p50": round(statistics.median(ts), 2),
            "latency_ms_p95": round(ts[int(len(ts) * 0.95) - 1], 2),
            "latency_ms_min": round(ts[0], 2),
            "latency_ms_max": round(ts[-1], 2),
            "peak_rss_mb": peak_rss_mb(),
            "rss_now_mb": round(proc.memory_info().rss / (1024 * 1024), 1),
            "threads": proc.num_threads(),
            "counts": {
                "face_landmarks": len(res.face_landmarks) if res.face_landmarks else 0,
                "pose_landmarks": len(res.pose_landmarks) if res.pose_landmarks else 0,
                "pose_world_landmarks": len(res.pose_world_landmarks) if res.pose_world_landmarks else 0,
                "left_hand_landmarks": len(res.left_hand_landmarks) if res.left_hand_landmarks else 0,
                "right_hand_landmarks": len(res.right_hand_landmarks) if res.right_hand_landmarks else 0,
                "left_hand_world_landmarks": len(res.left_hand_world_landmarks) if res.left_hand_world_landmarks else 0,
                "right_hand_world_landmarks": len(res.right_hand_world_landmarks) if res.right_hand_world_landmarks else 0,
                "face_blendshapes": len(res.face_blendshapes) if res.face_blendshapes else 0,
            },
        }
        out["images"][name] = entry
        print(name, json.dumps(entry["counts"]), "p50=%.2f ms" % entry["latency_ms_p50"], flush=True)

    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=2)
    print("golden written:", args.out)


if __name__ == "__main__":
    main()
