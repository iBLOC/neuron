import os, json, torch

REF = r"C:\t\acestep-probe\ref_lyrics_f32"
OUT = REF

enc = torch.load(os.path.join(REF, "encoder.pt"), map_location="cpu")
print("encoder.pt keys:", list(enc.keys()))

hidden = enc["encoder_hidden_states"].detach().float().cpu().numpy()
mask = enc["encoder_hidden_mask"].detach().float().cpu().numpy()
hidden_null = enc["encoder_hidden_states_null"].detach().float().cpu().numpy()
text = enc["encoder_text_hidden_states"].detach().float().cpu().numpy()
text_null = enc["encoder_text_hidden_states_null"].detach().float().cpu().numpy()

print("encoder_hidden_states", hidden.shape, hidden.dtype)
print("encoder_hidden_mask", mask.shape, mask.dtype, "sum per row:", mask.sum(axis=-1))
print("encoder_text_hidden_states", text.shape)

hidden.tofile(os.path.join(OUT, "enc_hidden.f32"))
mask.tofile(os.path.join(OUT, "enc_mask.f32"))
hidden_null.tofile(os.path.join(OUT, "enc_hidden_null.f32"))
text.tofile(os.path.join(OUT, "text_emb.f32"))
text_null.tofile(os.path.join(OUT, "text_emb_null.f32"))

meta = {
    "encoder_hidden_states": list(hidden.shape),
    "encoder_hidden_mask": list(mask.shape),
    "encoder_hidden_states_null": list(hidden_null.shape),
    "encoder_text_hidden_states": list(text.shape),
    "encoder_text_hidden_states_null": list(text_null.shape),
    "mask_sum_per_row": mask.sum(axis=-1).tolist(),
}
with open(os.path.join(OUT, "enc_meta.json"), "w", encoding="utf-8") as f:
    json.dump(meta, f, ensure_ascii=False, indent=2)
print("wrote enc_hidden.f32 / enc_mask.f32 / enc_hidden_null.f32 / text_emb.f32 / text_emb_null.f32")
