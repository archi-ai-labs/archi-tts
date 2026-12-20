"""Reference for `audio-check`: Python's babble_suspect and edge_silence on audio files.
Usage: dump_audio.py <out.jsonl> <dir with .f32 takes and cases.tsv>...
Besides each take as is, it adds variants that stress the rules: the take twice (more bursts),
quieter, with silence around it, cut short."""
import json, sys
import numpy as np
from vieneu_utils.core_utils import babble_suspect, edge_silence, max_expected_frames

rows = []
for d in sys.argv[2:]:
    for line in open(f"{d}/cases.tsv", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        name, ph = f[0], f[3]
        wav = np.fromfile(f"{d}/{name}.f32", "<f4")
        cap = min(300, max_expected_frames(ph))
        z = np.zeros(int(0.4 * 48000), np.float32)
        variants = {"as is": wav, "twice": np.concatenate([wav, wav]), "quiet": (wav * 0.01).astype(np.float32),
                    "padded": np.concatenate([z, wav, z]), "short": wav[: len(wav) // 3], "silence": z}
        for vname, w in variants.items():
            n_frames = int(round(len(w) / 3840))
            s = babble_suspect(w, 48000, ph, cap, n_frames)
            rows.append({"wav": w.tolist(), "phonemes": ph, "cap": cap, "n_frames": n_frames,
                         "suspect": [bool(s[0]), int(s[1]), int(s[2]), int(s[3])],
                         "edge": list(map(int, edge_silence(w, 48000))), "label": f"{d}/{name} {vname}"})
with open(sys.argv[1], "w") as out:
    for r in rows:
        out.write(json.dumps(r) + "\n")
print(len(rows), "takes")
