# -*- coding: utf-8 -*-
"""用官方 PyTorch 声码器跑参照 mel，落盘骨干输出（逐段对账用）。"""
import os, sys, types, importlib.machinery, importlib.abc, torch, numpy as np
from unittest.mock import MagicMock

STUB_ROOTS = ('torchvision', 'spacy', 'hangul_romanize', 'num2words', 'opencc', 'cutlet', 'torchaudio')

class _StubLoader(importlib.abc.Loader):
    def create_module(self, spec):
        m = types.ModuleType(spec.name)
        m.__spec__ = spec
        m.__path__ = []
        m.__version__ = '0.0.0-stub'
        m.__getattr__ = lambda n, _s=spec.name: MagicMock(name=_s)
        return m
    def exec_module(self, module):
        pass

class _StubFinder(importlib.abc.MetaPathFinder):
    def find_spec(self, fullname, path=None, target=None):
        if fullname.split('.')[0] in STUB_ROOTS:
            return importlib.machinery.ModuleSpec(fullname, _StubLoader(), is_package=True)
        return None

sys.meta_meta = None
sys.meta_path.insert(0, _StubFinder())
sys.path.insert(0, r'C:\t\acestep-probe\src\repo')

torch.set_float32_matmul_precision("highest")
torch.backends.cuda.matmul.allow_tf32 = False
torch.backends.cudnn.allow_tf32 = False

from acestep.music_dcae.music_vocoder import ADaMoSHiFiGANV1

REF = r"C:\t\acestep-probe\ref_lyrics_f32"
OUT = os.path.join(REF, "vocoder_ref")
os.makedirs(OUT, exist_ok=True)

m = torch.load(os.path.join(REF, "mel.pt"), map_location="cpu")["mel"]
print("mel", m.shape, m.dtype)

voc = ADaMoSHiFiGANV1.from_pretrained(r"C:\t\acestep-probe\ckpt\music_vocoder")
voc = voc.eval().float()

with torch.no_grad():
    for ch in range(m.shape[0]):
        mel_ch = m[ch]                # [1,128,856]（与上游 mels[:,0,:,:] 同形）
        y = voc.backbone(mel_ch)
        print(f"ch{ch} backbone", tuple(y.shape), float(y.abs().max()))
        y.detach().float().cpu().numpy().tofile(os.path.join(OUT, f"backbone_ch{ch}.f32"))
        h = voc.head(y)
        print(f"ch{ch} head", tuple(h.shape), float(h.abs().max()))
        h.detach().float().cpu().numpy().tofile(os.path.join(OUT, f"head_ch{ch}.f32"))
print("done ->", OUT)
