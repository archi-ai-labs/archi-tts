"""Reference for `chunk-check`: Python's chunks, gaps and per-chunk phonemes for long texts.
Usage: dump_chunks.py <out.jsonl> [text files...]
Each text file is cut at blank lines into documents of a few paragraphs; g2p/corpus.tsv (if
present) is grouped into documents too. The hand-written cases below always run."""
import json, os, re, sys
from vieneu_utils.phonemize_text import normalize_to_chunks_v3_with_gaps, phonemize_text_with_emotions

LONG = ("Trong quá trình triển khai hệ thống mới cho khách hàng ở nhiều tỉnh thành khác nhau "
        "chúng tôi đã gặp rất nhiều khó khăn về hạ tầng mạng và nhân lực vận hành tại chỗ "
        "nhưng nhờ sự hỗ trợ tận tình của các đối tác địa phương và đội ngũ kỹ thuật giàu kinh nghiệm "
        "dự án vẫn hoàn thành đúng tiến độ sau khi đã điều chỉnh kế hoạch nhiều lần trong khi ngân sách "
        "không hề tăng thêm so với dự kiến ban đầu vì vậy ban lãnh đạo rất hài lòng với kết quả đạt được")
CASES = [
    "Xin chào.",
    "Chương một\nNội dung của chương một bắt đầu ở đây, với vài câu ngắn. Rồi tiếp.",
    'Có phải anh ấy hỏi: "Rồi sao nữa? Mình phải làm đến bao giờ?", đúng không anh?',
    'Câu có ngoặc (thế à? thật không!) vẫn là một câu. Câu sau.',
    'Nháy lệch "không đóng. Câu hai. Câu ba!',
    "Giá vàng hôm nay là 3.5 triệu một chỉ. Lúc 8.30 sáng giá tăng nhẹ... Rồi giảm?! Thật sao?",
    LONG,
    LONG + ". " + LONG,
    "Năm 2031 dân số đạt 123456789 người, " * 8,
    "Một; hai: ba - bốn – năm — sáu, " * 12,
    "Hắn cười [cười] rồi bỏ đi. [thở dài] Thôi được. Để mai [hắng giọng] tính tiếp nhé.",
    "[cười]\n[thở dài]\nCâu cuối cùng của đoạn này khá dài để không bị gộp.",
    "Tiêu đề\n\n\nĐoạn một rất ngắn.\nĐoạn hai cũng ngắn.\n\nĐoạn ba thì dài hơn một chút để đủ hai mươi ký tự.",
    "Giá 100$ và 50 USD, tương đương 2.500.000 đồng. Email: test@example.com, web https://example.com/a?b=1.",
    "Mình vừa deploy bản mới lên production, nhớ check log và rollback nếu cần nhé team.",
    "a",
    "   \n  \n",
    "...",
    "Ừ. Ờ. Vâng. Dạ. Được.",
    "Thế kỷ XXI. Chương IV. Mục 3.2.1 của tài liệu kỹ thuật phiên bản 2.0.",
    "Anh ta nói «xin chào» rồi đi, ‘lạ thật’ tôi nghĩ. 「Câu」 kiểu Nhật『cũng có』.",
    "Số điện thoại 0912 345 678, gọi trước 17h ngày 20/12/2026 nhé!",
    "Dòng một\r\nDòng hai\rDòng ba với nhiều chữ hơn để đủ dài.",
    "Tab\tở giữa câu, và khoảng   trắng   nhiều chỗ.",
]

def docs_from_file(path, per_doc=4):
    paras = [p.strip() for p in re.split(r"\n\s*\n", open(path, encoding="utf-8").read()) if p.strip()]
    for i in range(0, len(paras), per_doc):
        yield "\n".join(paras[i:i + per_doc])

def docs_from_corpus(path, per_doc=6):
    lines = [l.split("\t")[0] for l in open(path, encoding="utf-8") if l.strip()]
    for i in range(0, len(lines), per_doc):
        group = lines[i:i + per_doc]
        # alternate joins: one paragraph, two paragraphs, run-on
        sep = ["\n", " ", "\n\n"][(i // per_doc) % 3]
        yield sep.join(group)

def fuzz(n, seed=1):
    """Random texts mixing words, punctuation, brackets (often unbalanced), numbers, newlines,
    cues and long unpunctuated runs: the cutting rules, not the wording, are under test."""
    import random
    r = random.Random(seed)
    words = ("và nhưng hoặc rồi nên vì nếu khi để do bởi sau trước trong mỗi đến tới cho tuy nhiên thế "
             "vậy đó như hai ba bốn năm mười trăm nghìn triệu một không nhà cửa trời mưa nắng đi về ăn "
             "học làm việc máy tính dự án khách hàng deploy server API team OK").split()
    punct = [".", ",", "?", "!", ";", ":", "...", "…", " -", " –", "?!", ".\"", "!)", "”"]
    opens = ['"', "(", "“", "«", "[", "‘"]
    extras = ["[cười]", "[thở dài]", "[hắng giọng]", "[lạ]", "3.5", "8.30", "12/5", "100$", "2.500.000",
              "1990", "XXI", "\n", "\n\n", "\r\n", "\t", "  "]
    out = []
    for _ in range(n):
        toks = []
        for _ in range(r.randint(1, 160)):
            x = r.random()
            if x < 0.72:
                toks.append(r.choice(words))
            elif x < 0.84:
                toks[-1:] = [(toks[-1] if toks else "") + r.choice(punct)]
            elif x < 0.90:
                toks.append(r.choice(opens) + r.choice(words))
            else:
                toks.append(r.choice(extras))
        out.append(" ".join(toks))
    return out

texts = list(CASES) + fuzz(400)
for f in sys.argv[2:]:
    texts += list(docs_from_file(f))
if os.path.exists("g2p/corpus.tsv"):
    texts += list(docs_from_corpus("g2p/corpus.tsv"))
with open(sys.argv[1], "w", encoding="utf-8") as out:
    for t in texts:
        chunks, gaps = normalize_to_chunks_v3_with_gaps(t)
        out.write(json.dumps({"text": t, "chunks": chunks, "gaps": gaps,
                              "phonemes": [phonemize_text_with_emotions(c) for c in chunks]},
                             ensure_ascii=False) + "\n")
print(len(texts), "texts")
