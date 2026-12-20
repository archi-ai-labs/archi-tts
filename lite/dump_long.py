"""Reference for `vieneu-rs-spike check-long`: whole texts through Python's Vieneu.infer, greedy,
no watermark. Usage: dump_long.py <out dir> → <out>/long.jsonl, <out>/L<i>.f32"""
import json, os, sys
os.environ.setdefault("HF_HUB_OFFLINE", "1")
import numpy as np
from vieneu import Vieneu
from vieneu_utils.phonemize_text import normalize_to_chunks_v3_with_gaps, phonemize_text_with_emotions

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
CASES = [
    ("Ngọc Huyền", "Chào bạn. Hôm nay mình sẽ giới thiệu nhanh về Dev Buddy, một ứng dụng nhỏ trên thanh menu của máy Mac. "
                   "Nó theo dõi các dự án, nhắc việc, và giờ đây còn đọc được tiếng Việt."),
    ("Thái Sơn", "Báo cáo tuần\nBản build lúc 9h30 đã chạy xong, 185 bài test đều qua. "
                 "Tuy nhiên vẫn còn hai lỗi nhỏ ở màn hình cài đặt.\n\nTuần sau: sửa lỗi, rồi phát hành bản 1.26."),
    ("Mai Anh", "Vâng."),
    ("Trúc Ly", "Được. Cảm ơn bạn nhé!"),
    ("Hải Đăng", 'Anh ấy hỏi: "Rồi sao nữa? Mình phải làm đến bao giờ?", đúng không anh? [thở dài] Thôi, để mai tính.'),
    ("Minh Đức", "Trong quá trình triển khai hệ thống mới cho khách hàng ở nhiều tỉnh thành khác nhau chúng tôi đã gặp "
                 "rất nhiều khó khăn về hạ tầng mạng và nhân lực vận hành tại chỗ nhưng nhờ sự hỗ trợ tận tình của các "
                 "đối tác địa phương và đội ngũ kỹ thuật giàu kinh nghiệm dự án vẫn hoàn thành đúng tiến độ sau khi đã "
                 "điều chỉnh kế hoạch nhiều lần."),
    ("Ngọc Trân", "Chương một\nNgày 20/12/2026, giá vàng tăng 2,5%, lên 3.500.000 đồng một chỉ. Nhiều người [cười] vội đi mua."),
]
tts = Vieneu()
with open(f"{out}/long.jsonl", "w", encoding="utf-8") as f:
    for i, (voice, text) in enumerate(CASES):
        chunks, gaps = normalize_to_chunks_v3_with_gaps(text)
        wav = tts.infer(text, voice=voice, temperature=0.0, apply_watermark=False)
        np.asarray(wav, "<f4").tofile(f"{out}/L{i}.f32")
        f.write(json.dumps({"name": f"L{i}", "voice": voice, "text": text, "chunks": chunks, "gaps": gaps,
                            "phonemes": [phonemize_text_with_emotions(c) for c in chunks]}, ensure_ascii=False) + "\n")
        print(i, voice, len(chunks), "chunks", round(len(wav) / 48000, 2), "s")
