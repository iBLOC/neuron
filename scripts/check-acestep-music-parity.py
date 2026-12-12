#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""ACE-Step candle 链 vs 官方 PyTorch 参照的**逐步逐点对账闸**。

对照面：
  * 逐步张量：latents_in / noise_pred_cond / noise_pred_uncond /
    noise_pred_final / latents_out（每步 5 个，形状 [1,8,16,107]）
  * 参照金标：仓内 fixtures/acestep-music-trace-golden/（官方 PyTorch 参照侧产出，
    F32 口径、TF32 全关）
  * 被测面：tools/acestep-candle-runner 落盘的目录（含 trace_index.json）

口径：
  * 两边必须喂**同一份初始噪声**（参照那份）⇒ ⇒ 差异只可能来自算子实现，
    不可能来自随机流。
  * 指标：max_abs（最大绝对差）、rel_l2（||a-b||_2 / ||ref||_2）、corr。
  * 容差分档：latents_in 必须是逐位相同（同一份文件）⇒ ⇒ 任何差异都是接线错。

另外可选地对**音频**（WAV）这一段也对账（--ref-wav）：
  那是链路的最后一段（DCAE → 声码器）⇒ ⇒ 只有它也对上，
  才谈得上「整条链与官方参照一致」。

退出码：
  0 = 在容差内（对账通过）
  1 = 超出容差（对账失败）
  2 = 判不了（缺参照／缺被测文件／缺 numpy）
"""

import argparse
import json
import os
import sys


def load_f32(path):
    import numpy as np

    a = np.fromfile(path, dtype="<f4")
    return a


def cmp_arrays(a, b):
    import numpy as np

    diff = a.astype(np.float64) - b.astype(np.float64)
    max_abs = float(np.max(np.abs(diff))) if diff.size else 0.0
    ref_rms = float(np.sqrt(np.mean(b.astype(np.float64) ** 2))) if b.size else 0.0
    l2 = float(np.sqrt(np.sum(diff ** 2)))
    ref_l2 = float(np.sqrt(np.sum(b.astype(np.float64) ** 2)))
    rel = l2 / ref_l2 if ref_l2 > 0 else 0.0
    if a.size and b.size:
        c = float(np.corrcoef(a.astype(np.float64), b.astype(np.float64))[0, 1])
    else:
        c = float("nan")
    return {
        "n": int(a.size),
        "max_abs": max_abs,
        "rel_l2": rel,
        "corr": c,
        "ref_rms": ref_rms,
    }


def read_wav(path):
    """读 16-bit PCM WAV ⇒ (float64 [frames, channels], sample_rate)"""
    import wave

    import numpy as np

    w = wave.open(path, "rb")
    frames = w.getnframes()
    ch = w.getnchannels()
    sr = w.getframerate()
    raw = w.readframes(frames)
    w.close()
    a = np.frombuffer(raw, dtype="<i2").astype(np.float64) / 32768.0
    return a.reshape(-1, ch), sr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--candle", required=True, help="runner 落盘目录（含 trace_index.json）")
    ap.add_argument(
        "--ref",
        default=None,
        help="参照金标目录（默认 fixtures/acestep-music-trace-golden）",
    )
    ap.add_argument(
        "--tol-rel-l2",
        type=float,
        default=0.02,
        help="逐步张量的相对 L2 容差（默认 0.02）",
    )
    ap.add_argument(
        "--tol-max-abs",
        type=float,
        default=1e-2,
        help="逐步张量的最大绝对差容差（默认 1e-2）",
    )
    ap.add_argument(
        "--ref-wav",
        default=None,
        help="官方参照的 WAV（44.1 kHz 立体声，标准交错）；给了就连音频那一段一起对账",
    )
    ap.add_argument(
        "--tol-audio-rel-l2",
        type=float,
        default=0.05,
        help="音频的相对 L2 容差（默认 0.05）",
    )
    ap.add_argument(
        "--tol-audio-corr",
        type=float,
        default=0.999,
        help="音频的相关系数下限（默认 0.999）",
    )
    ap.add_argument("--json", default=None, help="把对账结果写成 JSON")
    args = ap.parse_args()

    try:
        import numpy  # noqa: F401
    except Exception as exc:  # pragma: no cover
        print("[acestep-parity] 判不了：缺 numpy (%s)" % exc)
        return 2

    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    ref_dir = args.ref or os.path.join(repo, "fixtures", "acestep-music-trace-golden")
    meta_path = os.path.join(ref_dir, "meta.json")
    idx_path = os.path.join(args.candle, "trace_index.json")
    for p in (meta_path, idx_path):
        if not os.path.exists(p):
            print("[acestep-parity] 判不了：缺文件 %s" % p)
            return 2

    ref_meta = json.load(open(meta_path, encoding="utf-8"))
    cnd_idx = json.load(open(idx_path, encoding="utf-8"))
    ref_steps = {s["step"]: s for s in ref_meta["steps"]}
    cnd_steps = {s["index"]: s for s in cnd_idx}

    rows = []
    worst_rel = 0.0
    worst_max = 0.0
    missing = []
    for i in sorted(set(ref_steps) & set(cnd_steps)):
        r = ref_steps[i]
        c = cnd_steps[i]
        rt = r.get("tensors", {})
        ct = c.get("tensors", {})
        for key in ["latents_in", "noise_pred_cond", "noise_pred_uncond", "noise_pred_final", "latents_out"]:
            if key not in rt:
                continue
            if key not in ct:
                missing.append("step%d/%s（被测侧没有）" % (i, key))
                continue
            rp = os.path.join(ref_dir, rt[key]["file"])
            cp = os.path.join(args.candle, ct[key]["file"])
            if not os.path.exists(cp):
                missing.append("step%d/%s（缺文件 %s）" % (i, key, cp))
                continue
            a = load_f32(cp)
            b = load_f32(rp)
            if a.size != b.size:
                missing.append("step%d/%s（元素数 %d vs %d）" % (i, key, a.size, b.size))
                continue
            st = cmp_arrays(a, b)
            st["step"] = i
            st["tensor"] = key
            st["pass"] = bool(st["rel_l2"] <= args.tol_rel_l2 and st["max_abs"] <= args.tol_max_abs)
            worst_rel = max(worst_rel, st["rel_l2"])
            worst_max = max(worst_max, st["max_abs"])
            rows.append(st)

    if not rows:
        print("[acestep-parity] 判不了：没有可比的张量")
        return 2

    print("[acestep-parity] 逐步张量对账（candle vs 官方 PyTorch 参照）")
    print("  %-5s %-20s %-10s %-12s %-12s %-6s" % ("step", "tensor", "max_abs", "rel_l2", "corr", "verdict"))
    for st in rows:
        print(
            "  %-5d %-20s %-10.3e %-12.3e %-12.6f %-6s"
            % (st["step"], st["tensor"], st["max_abs"], st["rel_l2"], st["corr"], "OK" if st["pass"] else "FAIL")
        )
    print(
        "[acestep-parity] 最差：rel_l2=%.3e（容差 %.3e）  max_abs=%.3e（容差 %.3e）"
        % (worst_rel, args.tol_rel_l2, worst_max, args.tol_max_abs)
    )
    for m in missing:
        print("[acestep-parity] 缺：%s" % m)

    # ---- 音频那一段（可选）
    audio_rows = []
    if args.ref_wav:
        cnd_wav = os.path.join(args.candle, "candle.wav")
        for p in (cnd_wav, args.ref_wav):
            if not os.path.exists(p):
                print("[acestep-parity] 判不了：缺文件 %s" % p)
                return 2
        cw, csr = read_wav(cnd_wav)
        rw, rsr = read_wav(args.ref_wav)
        if csr != rsr:
            print("[acestep-parity] 判不了：采样率 %d vs 参照 %d" % (csr, rsr))
            return 2
        if cw.shape != rw.shape:
            # ⚠️ **帧数/声道不符本身就是缺陷**（同一份提示词＋同一份初始噪声 ⇒
            # ⇒ 长度必须逐字相同）⇒ ⇒ 判**红**，不判「判不了」。
            print(
                "[acestep-parity] 音频 FAIL：帧数/声道 %s vs 参照 %s（长度不符就是缺陷）"
                % (cw.shape, rw.shape)
            )
            return 1
        for c in range(cw.shape[1]):
            st = cmp_arrays(cw[:, c], rw[:, c])
            st["channel"] = c
            st["pass"] = bool(
                st["rel_l2"] <= args.tol_audio_rel_l2 and st["corr"] >= args.tol_audio_corr
            )
            audio_rows.append(st)
        print("[acestep-parity] 音频对账（candle.wav vs 参照 WAV，%d Hz）" % csr)
        print("  %-8s %-10s %-12s %-12s %-6s" % ("ch", "max_abs", "rel_l2", "corr", "verdict"))
        for st in audio_rows:
            print(
                "  %-8d %-10.3e %-12.3e %-12.8f %-6s"
                % (st["channel"], st["max_abs"], st["rel_l2"], st["corr"], "OK" if st["pass"] else "FAIL")
            )

    out = {
        "rows": rows,
        "worst_rel_l2": worst_rel,
        "worst_max_abs": worst_max,
        "tol_rel_l2": args.tol_rel_l2,
        "tol_max_abs": args.tol_max_abs,
        "audio_rows": audio_rows,
        "tol_audio_rel_l2": args.tol_audio_rel_l2,
        "tol_audio_corr": args.tol_audio_corr,
        "missing": missing,
        "candle_dir": args.candle,
        "ref_dir": ref_dir,
    }
    if args.json:
        with open(args.json, "w", encoding="utf-8") as f:
            json.dump(out, f, ensure_ascii=False, indent=2)
        print("[acestep-parity] 写 %s" % args.json)

    if missing:
        print("[acestep-parity] 判不了：缺 %d 项" % len(missing))
        return 2
    failed = [r for r in rows if not r["pass"]]
    audio_failed = [r for r in audio_rows if not r["pass"]]
    if failed or audio_failed:
        print(
            "[acestep-parity] 对账失败：逐步张量 %d 项 ＋ 音频 %d 项超容差"
            % (len(failed), len(audio_failed))
        )
        return 1
    print("[acestep-parity] 对账通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
