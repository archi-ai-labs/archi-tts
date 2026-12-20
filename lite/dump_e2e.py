"""Reference for `vieneu-rs-spike check`: Python's phonemes, token ids, frame cap, greedy codes
and audio for a set of (voice, text) cases, through vieneu's own ONNX engine (one chunk each).
Usage: dump_e2e.py <out dir>  → <out>/cases.tsv, <out>/<name>.i64, <out>/<name>.f32"""
import os, sys
os.environ.setdefault("HF_HUB_OFFLINE", "1")
import numpy as np
from vieneu import Vieneu
from vieneu_utils.phonemize_text import phonemize_text_with_emotions
from vieneu_utils.core_utils import max_expected_frames

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
tts = Vieneu(); eng = tts.engine; eng.babble_retries = 0
names = list(tts._preset_voices)
CASES = [
    (None, "Xin chào, đây là Dev Buddy, đọc thử bằng Rust."),
    (0, "Sáng nay trời Hà Nội se lạnh, nhiệt độ khoảng mười lăm độ."),
    (1, "Ngày 15/8/2025, giá tăng 12,5%."),
    (2, "Cuộc họp lúc 9h30 tại phòng 301, nhớ mang laptop nhé."),
    (3, "Mình vừa deploy bản mới lên production, nhớ check log nhé."),
    (4, "Hắn cười [cười] rồi bỏ đi."),
    (5, "[thở dài] Thôi, để mai tính."),
    (6, "Chào."),
    (7, "Vâng ạ"),
    (8, "Truy cập https://github.com/archi-ai-labs để xem mã nguồn."),
    (9, "Tổng chi phí là 1.250.000 đồng, tương đương 52,3 USD."),
    (10, "Thế kỷ XXI là thế kỷ của trí tuệ nhân tạo."),
    (11, "Bạn ơi, cho mình hỏi đường ra ga Hà Nội với."),
    (12, "[cười]"),
]
with open(f"{out}/cases.tsv", "w", encoding="utf-8") as f:
    for i, (vi, text) in enumerate(CASES):
        name = names[vi % len(names)] if vi is not None else tts._default_voice
        spk, ref = tts._resolve_ref(name, None, True, True)
        ph = phonemize_text_with_emotions(text)
        ids = eng.tokenizer.encode(ph, add_special_tokens=False).ids
        cap = max_expected_frames(ph)
        seen = []
        orig = eng._decode_codes
        eng._decode_codes = lambda c: (seen.append(np.asarray(c)), orig(c))[1]
        wav = eng.infer(phonemes=ph, speaker_emb=spk, ref_codes=ref, temperature=0.0)
        eng._decode_codes = orig
        codes = seen[0] if seen else np.zeros((0, 16), np.int64)
        np.asarray(codes, "<i8").tofile(f"{out}/{i}.i64")
        np.asarray(wav, "<f4").tofile(f"{out}/{i}.f32")
        f.write("\t".join([str(i), name, text, ph, " ".join(map(str, ids)), str(cap)]) + "\n")
        print(i, name, len(codes), "frames")
