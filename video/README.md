# Video hướng dẫn archi-tts

Video 68 giây dựng bằng [Remotion](https://www.remotion.dev): cài plugin, nhờ Claude đọc, rồi dùng trang Thử giọng đọc. Lời đọc tạo bằng chính archi-tts, nhạc nền soạn bằng code. Bản đã xuất nằm ở `docs/media/` và được nhúng vào README gốc.

## Dựng lại

Cần Node ≥ 18, `uv`, `ffmpeg`, và server archi-tts đang chạy (trang http://127.0.0.1:8770 mở được) để tạo lời đọc.

```bash
cd video
npm install
npm run narration   # lời đọc: scripts/narration.py → public/narration/*.wav, src/narration.json
npm run music       # nhạc nền: scripts/music.py → public/music.mp3
npm run studio      # xem và chỉnh trong Remotion Studio
npm run render      # out/archi-tts-guide.mp4 (1920×1080, 30 fps)
npm run media       # GIF từng bước, ảnh bìa và MP4 nén vào ../docs/media/
npm run banner      # banner đầu README: ../docs/media/banner.jpg
```

## Cấu trúc

| File | Việc |
|---|---|
| `scripts/narration.py` | Lời từng cảnh. Mỗi dòng có hai bản: phụ đề (viết đúng) và câu đưa cho máy đọc (tên tiếng Anh viết theo âm Việt khi máy đọc sai, ví dụ "ác-chi ti ti ét"; "Claude" để nguyên vì đọc nguyên đúng hơn). |
| `scripts/music.py` | Nhạc nền: ngũ cung La thứ, 84 BPM, pad, tiếng gảy kiểu đàn tranh, trống nhẹ. Không dùng mẫu âm thanh nào, nên không vướng bản quyền. |
| `src/timeline.ts` | Thứ tự và độ dài cảnh: mỗi cảnh dài bằng thao tác cần, và luôn đủ cho lời đọc. Đổi lời đọc thì video tự giãn theo. |
| `src/scenes.tsx` | Mở đầu (logo ghép từng ô pixel), cài đặt, nhờ Claude đọc, kết. |
| `src/WebDemo.tsx` | Trang Thử giọng đọc dựng lại đúng kích thước thật: con trỏ bấm qua menu giọng, ô gõ, Đọc thử, kịch bản, prompt; camera zoom theo chỗ đang thao tác. |
| `src/avatar.ts` | Chép từ `avatar()` trong `src/archi_tts/web_static/index.html`; trang đổi thì chép lại. |
| `src/kit.tsx` | Con trỏ, phụ đề chạy theo lời, thẻ bước (ô số, tên bước, thanh 3 đoạn), nền gradient với mắt trám ở góc. |
| `src/Banner.tsx` | Banner đầu README: `npm run banner` → `../docs/media/banner.jpg` (2560×800). |

Chuyển động theo `DESIGN.md`: vào bằng ease-out, không nảy; nhạc tự nhỏ xuống khi có lời đọc.
