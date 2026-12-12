import numpy as np, os, json

REF = r"C:\t\acestep-probe\ref_lyrics_f32"
CUT = r"C:\t\acestep-run\candle_parity2"

def rd(p, shape):
    return np.fromfile(p, dtype=np.float32).reshape(shape)

pairs = [
    ("text_emb", "text_emb", (1, 12, 768)),
    ("text_emb_null", "text_emb_null", (1, 12, 768)),
    ("encoder_hidden_states", "enc_hidden", (1, 71, 2560)),
    ("encoder_hidden_states_null", "enc_hidden_null", (1, 71, 2560)),
]
for ours_name, ref_name, shape in pairs:
    R = rd(os.path.join(REF, ref_name + ".f32"), shape)
    C = rd(os.path.join(CUT, ours_name + ".f32"), shape)
    d = C - R
    rel = np.linalg.norm(d) / np.linalg.norm(R)
    mx = np.abs(d).max()
    cc = float(np.corrcoef(C.reshape(-1), R.reshape(-1))[0, 1])
    print(f"{ours_name:30s} max_abs={mx:.3e} rel_l2={rel:.3e} corr={cc:.8f}")

rep = json.load(open(os.path.join(CUT, "candle_report.json"), encoding="utf-8"))
print()
print("rms", rep["rms"], "peak", rep["peak"], "frames", rep["frames"], "sr", rep["sample_rate"], "gen_ms", rep["generate_ms"])
