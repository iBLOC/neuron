import numpy as np, os

REF = r"C:\t\acestep-probe\ref_lyrics_f32\vocoder_ref"
CUT = r"C:\t\acestep-run\final_parity"

def rd(p, shape):
    return np.fromfile(p, dtype=np.float32).reshape(shape)

R = rd(os.path.join(REF, "backbone_ch0.f32"), (1, 512, 856))
C = rd(os.path.join(CUT, "vocoder_backbone_ch0.f32"), (1, 512, 856))
d = C - R
print("backbone ch0: max_abs", float(np.abs(d).max()), "rel_l2", float(np.linalg.norm(d)/np.linalg.norm(R)),
      "corr", float(np.corrcoef(C.reshape(-1), R.reshape(-1))[0,1]))
print("ref  absmax", float(np.abs(R).max()), "cut absmax", float(np.abs(C).max()))
# 沿时间轴看是否整体错位
for lag in range(-4, 5):
    if lag >= 0:
        a = R[:, :, lag:]; b = C[:, :, :856-lag]
    else:
        a = R[:, :, :856+lag]; b = C[:, :, -lag:]
    print(f"  lag={lag:+d} corr={float(np.corrcoef(a.reshape(-1), b.reshape(-1))[0,1]):.6f}")
